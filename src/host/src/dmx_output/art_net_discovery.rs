//! Finds Art-Net nodes: an `ArtPoll` on every network interface every 2.5 seconds. The DMX output
//! ports of each node that answers are offered like USB interfaces. Every interface has a socket of
//! its own on port 6454, so a reply tells where the node was heard, and the output sends through
//! the same socket. Lumeton also answers the polls of other controllers, as Art-Net requires.

#![deny(
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "an Art-Net packet comes from any device in the network: no index and no cast may trust it"
)]

use super::art_net_packets::{
    ART_NET_PORT, ArtPollReply, art_poll, is_art_poll, lumeton_poll_reply, read_art_poll_reply,
};
use super::discovery::{DeviceLocation, DmxOutputScan, FoundDmxOutput};
use crate::host_log::{Area, spawn_or_log};
use lumeton_engine::prefs::{DmxOutput, MacAddress};
use lumeton_engine::protocol::ArtNetPortView;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::num::NonZeroU8;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, Thread};
use std::time::{Duration, Instant};

/// Art-Net asks controllers to poll every 2.5 to 3 seconds.
const POLL_INTERVAL: Duration = Duration::from_millis(2500);
/// From the last answer: the time to the next poll, and the 3 seconds a node has to answer it.
const NODE_TIMEOUT: Duration = Duration::from_millis(2500 + 3000);
/// How often the thread reads the answers.
const LISTEN_INTERVAL: Duration = Duration::from_millis(50);

/// A network interface with an IPv4 address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct NetworkInterface {
    /// The name in the system, e.g. `enp3s0` or `Ethernet`.
    pub name: String,
    pub address: Ipv4Addr,
    /// The broadcast address of its network.
    pub broadcast: Ipv4Addr,
}

pub(super) trait NetworkInterfaces: Send + Sync {
    /// `None` when the system cannot say; then everything stays as it was.
    fn list(&self) -> Option<Vec<NetworkInterface>>;
}

pub(super) struct SystemNetworkInterfaces;

impl NetworkInterfaces for SystemNetworkInterfaces {
    fn list(&self) -> Option<Vec<NetworkInterface>> {
        let interfaces = if_addrs::get_if_addrs().ok()?;
        let ipv4 = interfaces.into_iter().filter_map(|interface| {
            let if_addrs::IfAddr::V4(address) = interface.addr else {
                return None;
            };
            // No node sits on the loopback.
            if address.ip.is_loopback() {
                return None;
            }
            // Computed from the netmask, because the system reports a useless address where none
            // was set.
            let broadcast = Ipv4Addr::from_bits(address.ip.to_bits() | !address.netmask.to_bits());
            Some(NetworkInterface {
                name: interface.name,
                address: address.ip,
                broadcast,
            })
        });
        Some(ipv4.collect())
    }
}

/// Both ports are 6454 outside of tests.
#[derive(Clone, Copy, Debug)]
pub(super) struct ArtNetPorts {
    pub own: u16,
    pub nodes: u16,
}

impl ArtNetPorts {
    pub(super) const ART_NET: Self = Self {
        own: ART_NET_PORT,
        nodes: ART_NET_PORT,
    };
}

/// How to reach an Art-Net port: its node, its Port-Address, and the socket of the interface that
/// heard the node.
#[derive(Clone, Debug)]
pub(crate) struct ArtNetNodeLocation {
    pub socket: Arc<UdpSocket>,
    pub node: SocketAddrV4,
    pub port_address: u16,
}

impl PartialEq for ArtNetNodeLocation {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.socket, &other.socket)
            && self.node == other.node
            && self.port_address == other.port_address
    }
}

impl Eq for ArtNetNodeLocation {}

struct InterfaceSocket {
    interface: NetworkInterface,
    socket: Arc<UdpSocket>,
    /// Linux and macOS hand broadcasts only to a socket bound to the broadcast address, so polls and
    /// replies that are broadcast come in here. Windows hands them to `socket`.
    broadcasts: Option<UdpSocket>,
}

/// The last answer of a node, or of one bound device of a node with more than four ports.
struct HeardNode {
    interface: String,
    socket: Arc<UdpSocket>,
    ip_address: Ipv4Addr,
    reply: ArtPollReply,
    heard_at: Instant,
}

impl HeardNode {
    /// 0 and 1 both mean the root device.
    fn bind_index(&self) -> u8 {
        self.reply.bind_index.max(1)
    }
}

pub(super) struct ArtNetDiscovery {
    interfaces: Arc<dyn NetworkInterfaces>,
    ports: ArtNetPorts,
    sockets: Vec<InterfaceSocket>,
    /// Why Lumeton cannot listen on an interface, one sentence each.
    unbound: Vec<String>,
    heard: Vec<HeardNode>,
    last_scan: Option<DmxOutputScan>,
    /// For the node report in Lumeton's own reply.
    polls_answered: u32,
}

/// Runs only while a client shows the DMX output settings or the prefs hold an Art-Net port. Until
/// then it binds no port and sends nothing, so with USB interfaces alone there is no network
/// traffic and no question from the Windows firewall.
pub(crate) struct ArtNetSearch {
    wanted: Arc<AtomicBool>,
    /// `None` when the system gave no thread, and in tests.
    thread: Option<Thread>,
}

impl ArtNetSearch {
    pub(super) fn new(
        discovery: ArtNetDiscovery,
        report: impl Fn(DmxOutputScan) + Send + 'static,
    ) -> Self {
        let wanted = Arc::new(AtomicBool::new(false));
        let looking = Arc::clone(&wanted);
        let cannot = "Art-Net nodes cannot be looked for";
        let started = spawn_or_log(Area::Dmx, "art-net discovery", cannot, move || {
            search(discovery, &looking, &report);
        });
        Self {
            wanted,
            thread: started.map(|handle| handle.thread().clone()),
        }
    }

    /// A search that never starts.
    #[cfg(test)]
    pub(crate) fn without_devices() -> Self {
        Self {
            wanted: Arc::new(AtomicBool::new(false)),
            thread: None,
        }
    }

    /// When not `wanted`, the search closes its sockets and forgets its nodes.
    pub(crate) fn want(&self, wanted: bool) {
        if self.wanted.swap(wanted, Ordering::SeqCst) != wanted
            && let Some(thread) = &self.thread
        {
            thread.unpark();
        }
    }
}

/// Polls and listens while `wanted`, and calls `report` whenever the result changes. Never returns.
fn search(mut discovery: ArtNetDiscovery, wanted: &AtomicBool, report: &dyn Fn(DmxOutputScan)) {
    let mut next_poll = Instant::now();
    loop {
        let now = Instant::now();
        let looking = wanted.load(Ordering::SeqCst);
        if looking {
            if now >= next_poll {
                discovery.poll();
                next_poll = now + POLL_INTERVAL;
            }
            discovery.listen(now);
        } else {
            discovery.stop();
        }
        if let Some(scan) = discovery.scan(now) {
            report(scan);
        }
        if looking {
            thread::sleep(LISTEN_INTERVAL);
        } else {
            // `want` wakes this. A wake-up that came first lets it pass at once.
            thread::park();
            next_poll = Instant::now();
        }
    }
}

impl ArtNetDiscovery {
    pub(super) fn new(interfaces: Arc<dyn NetworkInterfaces>, ports: ArtNetPorts) -> Self {
        Self {
            interfaces,
            ports,
            sockets: Vec::new(),
            unbound: Vec::new(),
            heard: Vec::new(),
            last_scan: None,
            polls_answered: 0,
        }
    }

    /// Closes every socket and forgets the nodes.
    fn stop(&mut self) {
        self.sockets.clear();
        self.heard.clear();
        self.unbound.clear();
    }

    /// Follows the interfaces of the computer and sends an `ArtPoll` on each.
    pub(super) fn poll(&mut self) {
        if let Some(interfaces) = self.interfaces.list() {
            self.follow_interfaces(interfaces);
        }
        let poll = art_poll();
        for InterfaceSocket {
            interface, socket, ..
        } in &self.sockets
        {
            // Without a cable the poll cannot leave, and the nodes there time out.
            let _ = socket.send_to(&poll, (interface.broadcast, self.ports.nodes));
        }
    }

    fn follow_interfaces(&mut self, interfaces: Vec<NetworkInterface>) {
        // An interface with the same address keeps its socket, because an output may use it.
        // Another netmask only changes where it broadcasts.
        for known in &mut self.sockets {
            let address = known.interface.address;
            let listed = interfaces.iter().find(|i| i.address == address);
            if let Some(listed) = listed.filter(|i| **i != known.interface) {
                known.broadcasts = None;
                known.broadcasts = bind_broadcasts(listed, self.ports.own);
                known.interface = listed.clone();
            }
        }
        self.sockets
            .retain(|socket| interfaces.contains(&socket.interface));
        self.heard.retain(|node| {
            let socket = &node.socket;
            self.sockets.iter().any(|s| Arc::ptr_eq(&s.socket, socket))
        });
        self.unbound.clear();
        for interface in interfaces {
            if self.sockets.iter().any(|s| s.interface == interface) {
                continue;
            }
            match bind(&interface, self.ports.own) {
                Ok(socket) => {
                    let broadcasts = bind_broadcasts(&interface, self.ports.own);
                    self.sockets.push(InterfaceSocket {
                        interface,
                        socket: Arc::new(socket),
                        broadcasts,
                    });
                }
                Err(error) if error.kind() == io::ErrorKind::AddrInUse => {
                    self.unbound.push(format!(
                        "Another program holds the Art-Net port {} on {}, so Lumeton finds no Art-Net nodes there.",
                        self.ports.own, interface.name
                    ));
                }
                Err(error) => self.unbound.push(format!(
                    "Lumeton cannot listen for Art-Net nodes on {}: {error}",
                    interface.name
                )),
            }
        }
    }

    /// Reads every answer and replies to the polls of other controllers.
    pub(super) fn listen(&mut self, now: Instant) {
        let mut packet = [0; 1024];
        for InterfaceSocket {
            interface,
            socket,
            broadcasts,
        } in &self.sockets
        {
            let receiving = std::iter::once(socket.as_ref()).chain(broadcasts);
            for receiving in receiving {
                loop {
                    let (length, from) = match receiving.recv_from(&mut packet) {
                        Ok(received) => received,
                        // Windows reports this when an earlier packet found nobody at its port.
                        // More answers may wait behind it.
                        Err(error) if error.kind() == io::ErrorKind::ConnectionReset => continue,
                        Err(_) => break,
                    };
                    let SocketAddr::V4(from) = from else { continue };
                    // The system never returns more than the buffer holds.
                    let Some(packet) = packet.get(..length) else {
                        continue;
                    };
                    if is_art_poll(packet) {
                        // Lumeton's own poll comes back as a broadcast.
                        let own = self
                            .sockets
                            .iter()
                            .any(|s| s.socket.local_addr().ok() == Some(SocketAddr::V4(from)));
                        if !own {
                            let reply = lumeton_poll_reply(interface.address, self.polls_answered);
                            self.polls_answered = self.polls_answered.wrapping_add(1);
                            // A controller that cannot be reached polls again.
                            let _ = socket.send_to(&reply, from);
                        }
                        continue;
                    }
                    let Some(reply) = read_art_poll_reply(packet) else {
                        continue;
                    };
                    let heard = HeardNode {
                        interface: interface.name.clone(),
                        socket: Arc::clone(socket),
                        ip_address: *from.ip(),
                        reply,
                        heard_at: now,
                    };
                    let same = self.heard.iter_mut().find(|node| {
                        Arc::ptr_eq(&node.socket, socket)
                            && node.ip_address == heard.ip_address
                            && node.bind_index() == heard.bind_index()
                    });
                    match same {
                        Some(node) => *node = heard,
                        None => self.heard.push(heard),
                    }
                }
            }
        }
    }

    /// `None` if nothing changed since the last scan.
    pub(super) fn scan(&mut self, now: Instant) -> Option<DmxOutputScan> {
        self.heard
            .retain(|node| now.saturating_duration_since(node.heard_at) < NODE_TIMEOUT);
        let scan = scan(&self.heard, &self.unbound, self.ports.nodes);
        if self.last_scan.as_ref() == Some(&scan) {
            return None;
        }
        self.last_scan = Some(scan.clone());
        Some(scan)
    }
}

/// A non-blocking socket that may broadcast.
fn bind(interface: &NetworkInterface, port: u16) -> io::Result<UdpSocket> {
    let socket = UdpSocket::bind((interface.address, port))?;
    socket.set_broadcast(true)?;
    socket.set_nonblocking(true)?;
    Ok(socket)
}

/// A second socket on the broadcast address, which Linux and macOS need to hear broadcasts. A failure
/// only goes to `host.log`, because then Lumeton just misses the polls of other controllers.
#[cfg(unix)]
fn bind_broadcasts(interface: &NetworkInterface, port: u16) -> Option<UdpSocket> {
    if interface.broadcast == interface.address {
        return None;
    }
    let bound = UdpSocket::bind((interface.broadcast, port))
        .and_then(|socket| socket.set_nonblocking(true).map(|()| socket));
    match bound {
        Ok(socket) => Some(socket),
        Err(error) => {
            crate::host_log::host_log(
                Area::Dmx,
                format_args!(
                    "Lumeton cannot hear Art-Net broadcasts on {}: {error}",
                    interface.name
                ),
            );
            None
        }
    }
}

#[cfg(not(unix))]
fn bind_broadcasts(_interface: &NetworkInterface, _port: u16) -> Option<UdpSocket> {
    None
}

/// The output ports of each node, numbered from 1. A node heard on two interfaces is offered once,
/// on the first by name.
fn scan(heard: &[HeardNode], unbound: &[String], node_port: u16) -> DmxOutputScan {
    let mut scan = DmxOutputScan {
        found: Vec::new(),
        unusable: unbound.to_vec(),
    };
    let mut nodes: Vec<&HeardNode> = heard.iter().collect();
    nodes.sort_by(|a, b| {
        let key = |node: &HeardNode| (node.interface.clone(), node.ip_address, node.bind_index());
        key(a).cmp(&key(b))
    });
    let mut offered: Vec<(MacAddress, u8)> = Vec::new();
    for node in nodes {
        // Other controllers answer polls too, but have no ports to offer.
        if node.reply.output_ports.iter().all(Option::is_none) {
            continue;
        }
        let Some(mac_address) = node.reply.mac_address else {
            scan.unusable.push(format!(
                "Art-Net node {} at {} on {} does not tell its MAC address, so Lumeton cannot tell it from others and does not offer it.",
                node_name(&node.reply),
                node.ip_address,
                node.interface
            ));
            continue;
        };
        if offered.contains(&(mac_address, node.bind_index())) {
            continue;
        }
        offered.push((mac_address, node.bind_index()));
        for port_address in node.reply.output_ports.iter().flatten() {
            let port_number = scan
                .found
                .iter()
                .filter(|found| {
                    matches!(&found.output, DmxOutput::ArtNetPort { mac_address: m, .. } if *m == mac_address)
                })
                .count()
                + 1;
            let Some(port) = u8::try_from(port_number).ok().and_then(NonZeroU8::new) else {
                continue;
            };
            scan.found.push(FoundDmxOutput {
                output: DmxOutput::ArtNetPort { mac_address, port },
                location: DeviceLocation::ArtNetNode(ArtNetNodeLocation {
                    socket: Arc::clone(&node.socket),
                    node: SocketAddrV4::new(node.ip_address, node_port),
                    port_address: *port_address,
                }),
                usb_access_denied: None,
                dmxking_product: None,
                art_net: Some(ArtNetPortView {
                    port_name: node.reply.port_name.clone(),
                    node_name: node.reply.long_name.clone(),
                    ip_address: node.ip_address,
                    port_address: *port_address,
                    network_interface: node.interface.clone(),
                }),
            });
        }
    }
    scan
}

/// The long name, or the short one if that is empty.
fn node_name(reply: &ArtPollReply) -> &str {
    if reply.long_name.is_empty() {
        &reply.port_name
    } else {
        &reply.long_name
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::art_net_packets::{art_poll_reply_bytes, read_art_dmx};
    use super::*;

    /// One `ArtPollReply` of a simulated node: MAC, BindIndex, PortName and its ports as (port
    /// type, SwOut).
    pub(crate) type BoundDevice<'a> = ([u8; 6], u8, &'a str, &'a [(u8, u8)]);

    pub(crate) const DMX_OUT: u8 = 0x80;
    pub(crate) const DMX_IN: u8 = 0x40;
    pub(crate) const MAC: [u8; 6] = [0x00, 0x1a, 0x2b, 0x3c, 0x4d, 0x5e];

    /// The only interface is the loopback, so a poll goes straight to the node.
    pub(crate) struct Loopback;

    impl NetworkInterfaces for Loopback {
        fn list(&self) -> Option<Vec<NetworkInterface>> {
            Some(vec![NetworkInterface {
                name: "lo".into(),
                address: Ipv4Addr::LOCALHOST,
                broadcast: Ipv4Addr::LOCALHOST,
            }])
        }
    }

    /// A node on localhost that answers polls and receives `ArtDmx`.
    pub(crate) struct SimulatedNode {
        socket: UdpSocket,
    }

    impl SimulatedNode {
        pub(crate) fn new() -> Self {
            let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            Self { socket }
        }

        pub(crate) fn address(&self) -> SocketAddrV4 {
            match self.socket.local_addr().unwrap() {
                SocketAddr::V4(address) => address,
                SocketAddr::V6(address) => panic!("{address} is no IPv4 address"),
            }
        }

        /// A discovery that polls this node.
        pub(crate) fn discovery(&self) -> ArtNetDiscovery {
            let nodes = self.socket.local_addr().unwrap().port();
            ArtNetDiscovery::new(Arc::new(Loopback), ArtNetPorts { own: 0, nodes })
        }

        /// Waits for the next poll and answers with one reply per bound device, all with Net 0 and
        /// Sub-Net 1.
        pub(crate) fn answer_poll(&self, bound_devices: &[BoundDevice]) {
            let mut packet = [0; 1024];
            loop {
                let (length, from) = self.socket.recv_from(&mut packet).unwrap();
                if packet[..length] == art_poll() {
                    for (mac, bind_index, port_name, ports) in bound_devices {
                        let reply = art_poll_reply_bytes(
                            Ipv4Addr::LOCALHOST,
                            *mac,
                            *bind_index,
                            port_name,
                            0,
                            1,
                            ports,
                        );
                        self.socket.send_to(&reply, from).unwrap();
                    }
                    return;
                }
            }
        }

        /// Port-Address, sequence number and channels of the next `ArtDmx`.
        pub(crate) fn receive_dmx(&self) -> (u16, u8, Vec<u8>) {
            let mut packet = [0; 1024];
            loop {
                let (length, _) = self.socket.recv_from(&mut packet).unwrap();
                if let Some(dmx) = read_art_dmx(&packet[..length]) {
                    return dmx;
                }
            }
        }
    }

    /// Polls `node`, lets it answer and waits for the scan.
    pub(crate) fn poll_and_scan(
        discovery: &mut ArtNetDiscovery,
        node: &SimulatedNode,
        bound_devices: &[BoundDevice],
    ) -> DmxOutputScan {
        // The very first scan always counts as new, and a Mac delivers the answer only after it.
        discovery.scan(Instant::now());
        discovery.poll();
        node.answer_poll(bound_devices);
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let now = Instant::now();
            discovery.listen(now);
            if let Some(scan) = discovery.scan(now) {
                return scan;
            }
            assert!(now < deadline, "no new scan");
            thread::sleep(Duration::from_millis(2));
        }
    }

    fn ports(scan: &DmxOutputScan) -> Vec<(String, u16, String)> {
        scan.found
            .iter()
            .map(|found| {
                let view = found.art_net.as_ref().unwrap();
                (
                    found.output.to_string(),
                    view.port_address,
                    view.port_name.clone(),
                )
            })
            .collect()
    }

    #[test]
    fn each_dmx_output_port_of_a_node_is_offered_numbered_from_1_with_its_port_address() {
        let node = SimulatedNode::new();
        let mut discovery = node.discovery();
        // Six ports: four on the root device, one of them only an input, and two on a bound device.
        let root: &[(u8, u8)] = &[(DMX_OUT, 0), (DMX_IN, 1), (DMX_OUT, 2), (DMX_OUT, 3)];
        let bound: &[(u8, u8)] = &[(DMX_OUT, 4), (DMX_OUT, 5)];
        let scan = poll_and_scan(
            &mut discovery,
            &node,
            &[(MAC, 2, "Rear", bound), (MAC, 0, "Front", root)],
        );
        assert_eq!(
            ports(&scan),
            [
                (
                    "Art-Net node 00:1a:2b:3c:4d:5e port 1".into(),
                    0x10,
                    "Front".into()
                ),
                (
                    "Art-Net node 00:1a:2b:3c:4d:5e port 2".into(),
                    0x12,
                    "Front".into()
                ),
                (
                    "Art-Net node 00:1a:2b:3c:4d:5e port 3".into(),
                    0x13,
                    "Front".into()
                ),
                (
                    "Art-Net node 00:1a:2b:3c:4d:5e port 4".into(),
                    0x14,
                    "Rear".into()
                ),
                (
                    "Art-Net node 00:1a:2b:3c:4d:5e port 5".into(),
                    0x15,
                    "Rear".into()
                ),
            ]
        );
        let view = scan.found[0].art_net.as_ref().unwrap();
        assert_eq!(
            (
                view.network_interface.as_str(),
                view.ip_address,
                view.node_name.as_str()
            ),
            ("lo", Ipv4Addr::LOCALHOST, "Simulated Node")
        );
        assert!(scan.unusable.is_empty());
        // The same answer again is no news.
        discovery.poll();
        node.answer_poll(&[(MAC, 2, "Rear", bound), (MAC, 0, "Front", root)]);
        thread::sleep(Duration::from_millis(50));
        let now = Instant::now();
        discovery.listen(now);
        assert_eq!(discovery.scan(now), None);
        let gone = discovery.scan(now + NODE_TIMEOUT).unwrap();
        assert!(gone.found.is_empty());
    }

    #[test]
    fn lumeton_answers_the_poll_of_another_controller_and_offers_no_controller() {
        let node = SimulatedNode::new();
        let mut discovery = node.discovery();
        // The first poll opens the socket.
        discovery.poll();
        let lumeton = discovery.sockets[0].socket.local_addr().unwrap();
        let controller = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        controller
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        controller.send_to(&art_poll(), lumeton).unwrap();
        let mut packet = [0; 1024];
        let reply = loop {
            discovery.listen(Instant::now());
            if let Ok((length, _)) = controller.recv_from(&mut packet) {
                break read_art_poll_reply(&packet[..length]).unwrap();
            }
        };
        assert_eq!(reply.long_name, "Lumeton");

        // Lumeton ignores its own poll, and the reply of a controller offers nothing.
        let own = &discovery.sockets[0].socket;
        own.send_to(&art_poll(), lumeton).unwrap();
        let reply = lumeton_poll_reply(Ipv4Addr::LOCALHOST, 0);
        controller.send_to(&reply, lumeton).unwrap();
        thread::sleep(Duration::from_millis(50));
        let now = Instant::now();
        discovery.listen(now);
        let scan = discovery.scan(now).unwrap();
        assert!(scan.found.is_empty() && scan.unusable.is_empty());
        controller
            .set_read_timeout(Some(Duration::from_millis(50)))
            .unwrap();
        assert!(controller.recv_from(&mut packet).is_err(), "answered again");
    }

    /// The loopback with a broadcast address that a test can change.
    struct Renumbered(std::sync::Mutex<Ipv4Addr>);

    impl NetworkInterfaces for Renumbered {
        fn list(&self) -> Option<Vec<NetworkInterface>> {
            let mut interfaces = Loopback.list()?;
            interfaces[0].broadcast = *self.0.lock().unwrap();
            Some(interfaces)
        }
    }

    #[test]
    fn an_interface_that_gets_another_netmask_keeps_the_socket_an_output_may_hold() {
        let interfaces = Arc::new(Renumbered(std::sync::Mutex::new(Ipv4Addr::LOCALHOST)));
        let ports = ArtNetPorts { own: 0, nodes: 9 };
        let mut discovery = ArtNetDiscovery::new(interfaces.clone(), ports);
        discovery.poll();
        let held = Arc::clone(&discovery.sockets[0].socket);
        let wider = Ipv4Addr::new(127, 255, 255, 255);
        *interfaces.0.lock().unwrap() = wider;
        discovery.poll();
        assert_eq!(discovery.sockets.len(), 1);
        assert!(Arc::ptr_eq(&discovery.sockets[0].socket, &held));
        assert_eq!(discovery.sockets[0].interface.broadcast, wider);
    }

    #[test]
    fn a_node_without_a_mac_address_is_not_offered_and_says_why() {
        let node = SimulatedNode::new();
        let mut discovery = node.discovery();
        let scan = poll_and_scan(
            &mut discovery,
            &node,
            &[([0; 6], 0, "Cheap node", &[(DMX_OUT, 0)])],
        );
        assert!(scan.found.is_empty());
        assert_eq!(
            scan.unusable,
            [
                "Art-Net node Simulated Node at 127.0.0.1 on lo does not tell its MAC address, so Lumeton cannot tell it from others and does not offer it."
            ]
        );
    }
}
