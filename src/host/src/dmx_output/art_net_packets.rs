//! The three Art-Net 4 packets Lumeton uses: `ArtPoll`, `ArtPollReply` and `ArtDmx`. Built here and
//! not by a crate, which would allocate per frame and refuse the short replies of older nodes.

#![deny(
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "an Art-Net packet comes from any device in the network: no index and no cast may trust it"
)]

use lumeton_engine::dmx::{DmxUniverse, UNIVERSE_SIZE};
use lumeton_engine::prefs::MacAddress;
use std::net::Ipv4Addr;

/// Art-Net uses this port, 0x1936, as source and destination.
pub(super) const ART_NET_PORT: u16 = 0x1936;

const ID: &[u8; 8] = b"Art-Net\0";
const OP_POLL: u16 = 0x2000;
const OP_POLL_REPLY: u16 = 0x2100;
const OP_DMX: u16 = 0x5000;
const PROTOCOL_VERSION: u16 = 14;

/// A node with more ports sends one reply per four, told apart by `BindIndex`.
pub(super) const PORTS_PER_REPLY: usize = 4;

/// Asks nodes to answer only when polled, without diagnostics.
pub(super) fn art_poll() -> [u8; 14] {
    let mut packet = [0; 14];
    packet[..8].copy_from_slice(ID);
    packet[8..10].copy_from_slice(&OP_POLL.to_le_bytes());
    packet[10..12].copy_from_slice(&PROTOCOL_VERSION.to_be_bytes());
    packet
}

/// The oldest polls end after the protocol version.
pub(super) fn is_art_poll(packet: &[u8]) -> bool {
    packet
        .first_chunk::<12>()
        .is_some_and(|head| head.starts_with(ID) && head[8..10] == OP_POLL.to_le_bytes())
}

/// The length of a whole `ArtPollReply` in Art-Net 4.
const POLL_REPLY_LENGTH: usize = 239;
/// `OemUnknown`: Lumeton has no OEM code.
const OEM_UNKNOWN: u16 = 0x00FF;
/// `StController` in the field `Style`.
const STYLE_CONTROLLER: u8 = 0x01;
/// `RcPowerOk` in the node report.
const REPORT_POWER_OK: u16 = 0x0001;
/// Bit 3 of `Status2`: 15-bit Port-Addresses (Art-Net 3 and 4).
const STATUS2_PORT_ADDRESS_15_BIT: u8 = 0x08;

/// Lumeton's answer to the poll of another controller: a controller without ports that sends at
/// most 44 frames a second. `replies_sent` is for the node report.
pub(super) fn lumeton_poll_reply(
    ip_address: Ipv4Addr,
    replies_sent: u32,
) -> [u8; POLL_REPLY_LENGTH] {
    let mut packet = [0; POLL_REPLY_LENGTH];
    packet[..8].copy_from_slice(ID);
    packet[8..10].copy_from_slice(&OP_POLL_REPLY.to_le_bytes());
    packet[10..14].copy_from_slice(&ip_address.octets());
    packet[14..16].copy_from_slice(&ART_NET_PORT.to_le_bytes());
    packet[20..22].copy_from_slice(&OEM_UNKNOWN.to_be_bytes());
    write_text(&mut packet[26..44], "Lumeton");
    write_text(&mut packet[44..108], "Lumeton");
    let report = format!(
        "#{REPORT_POWER_OK:04x} [{:04}] Lumeton sends DMX",
        replies_sent % 10_000
    );
    write_text(&mut packet[108..172], &report);
    packet[200] = STYLE_CONTROLLER;
    packet[207..211].copy_from_slice(&ip_address.octets());
    packet[211] = 1;
    packet[212] = STATUS2_PORT_ADDRESS_15_BIT;
    packet[226..228].copy_from_slice(&44_u16.to_be_bytes());
    packet
}

/// Leaves at least one zero at the end of the field.
fn write_text(field: &mut [u8], text: &str) {
    let room = field.len().saturating_sub(1);
    for (to, from) in field.iter_mut().zip(text.as_bytes()).take(room) {
        *to = *from;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ArtPollReply {
    /// `None` when the node does not know its MAC address.
    pub mac_address: Option<MacAddress>,
    /// 0 and 1 both mean the root device; bound devices count on from 2.
    pub bind_index: u8,
    /// `PortName` (called `ShortName` before Art-Net 4 1.4dp).
    pub port_name: String,
    pub long_name: String,
    /// The Port-Address of each port that sends out DMX512; `None` for anything else.
    pub output_ports: [Option<u16>; PORTS_PER_REPLY],
}

/// Everything up to the MAC address. Missing fields after it count as zero.
const MIN_POLL_REPLY_LENGTH: usize = 207;

/// `None` for any other packet.
pub(super) fn read_art_poll_reply(packet: &[u8]) -> Option<ArtPollReply> {
    // This makes every field up to the MAC address safe to read.
    let head = packet.first_chunk::<MIN_POLL_REPLY_LENGTH>()?;
    if !head.starts_with(ID) || u16::from_le_bytes([head[8], head[9]]) != OP_POLL_REPLY {
        return None;
    }
    let net_switch = u16::from(head[18] & 0x7F);
    let sub_switch = u16::from(head[19] & 0x0F);
    let mut output_ports = [None; PORTS_PER_REPLY];
    let port_types = &head[174..178];
    let sw_outs = &head[190..194];
    for ((port, &port_type), &sw_out) in output_ports.iter_mut().zip(port_types).zip(sw_outs) {
        let outputs_from_network = port_type & 0x80 != 0;
        let dmx512 = port_type & 0x3F == 0;
        if outputs_from_network && dmx512 {
            let universe = u16::from(sw_out & 0x0F);
            *port = Some(net_switch << 8 | sub_switch << 4 | universe);
        }
    }
    let mut mac_address = [0; 6];
    mac_address.copy_from_slice(&head[201..207]);
    Some(ArtPollReply {
        mac_address: MacAddress::new(mac_address),
        // A field the shortest reply leaves out is zero.
        bind_index: packet.get(211).copied().unwrap_or(0),
        port_name: text(&head[26..44]),
        long_name: text(&head[44..108]),
        output_ports,
    })
}

/// Up to the first zero.
fn text(field: &[u8]) -> String {
    let name = field.split(|&byte| byte == 0).next().unwrap_or_default();
    String::from_utf8_lossy(name).trim().to_string()
}

const DMX_HEADER_LENGTH: usize = 18;
/// The length field of an `ArtDmx`: a whole universe.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a universe has 512 channels, far below u16::MAX"
)]
const DMX_DATA_LENGTH: u16 = UNIVERSE_SIZE as u16;

/// One packet per output, filled anew for each frame without allocating.
pub(super) struct ArtDmxPacket {
    bytes: [u8; DMX_HEADER_LENGTH + UNIVERSE_SIZE],
}

impl ArtDmxPacket {
    pub(super) fn new(port_address: u16) -> Self {
        let mut bytes = [0; DMX_HEADER_LENGTH + UNIVERSE_SIZE];
        bytes[..8].copy_from_slice(ID);
        bytes[8..10].copy_from_slice(&OP_DMX.to_le_bytes());
        bytes[10..12].copy_from_slice(&PROTOCOL_VERSION.to_be_bytes());
        bytes[16..18].copy_from_slice(&DMX_DATA_LENGTH.to_be_bytes());
        let mut packet = Self { bytes };
        packet.set_port_address(port_address);
        packet
    }

    pub(super) fn set_port_address(&mut self, port_address: u16) {
        self.bytes[14] = (port_address & 0xFF) as u8;
        self.bytes[15] = ((port_address >> 8) & 0x7F) as u8;
    }

    /// The sequence number runs from 1 to 255, so a node can sort packets that overtook each other.
    /// 0 would switch that off.
    pub(super) fn fill(&mut self, universe: &DmxUniverse) -> &[u8] {
        let sequence = self.bytes[12];
        self.bytes[12] = if sequence == u8::MAX { 1 } else { sequence + 1 };
        self.bytes[DMX_HEADER_LENGTH..].copy_from_slice(universe.bytes());
        &self.bytes
    }
}

/// A reply as a node sends it, with ports as `(port type, SwOut)`.
#[cfg(test)]
pub(super) fn art_poll_reply_bytes(
    ip_address: Ipv4Addr,
    mac_address: [u8; 6],
    bind_index: u8,
    port_name: &str,
    net_switch: u8,
    sub_switch: u8,
    ports: &[(u8, u8)],
) -> Vec<u8> {
    let mut packet = vec![0; 239];
    packet[..8].copy_from_slice(ID);
    packet[8..10].copy_from_slice(&OP_POLL_REPLY.to_le_bytes());
    packet[10..14].copy_from_slice(&ip_address.octets());
    packet[14..16].copy_from_slice(&ART_NET_PORT.to_le_bytes());
    packet[18] = net_switch;
    packet[19] = sub_switch;
    packet[26..26 + port_name.len()].copy_from_slice(port_name.as_bytes());
    let long_name = b"Simulated Node";
    packet[44..44 + long_name.len()].copy_from_slice(long_name);
    packet[173] = u8::try_from(ports.len()).unwrap();
    for (index, (port_type, sw_out)) in ports.iter().enumerate() {
        packet[174 + index] = *port_type;
        packet[190 + index] = *sw_out;
    }
    packet[201..207].copy_from_slice(&mac_address);
    packet[207..211].copy_from_slice(&ip_address.octets());
    packet[211] = bind_index;
    packet
}

/// The Port-Address, sequence number and channels of an `ArtDmx`.
#[cfg(test)]
pub(super) fn read_art_dmx(packet: &[u8]) -> Option<(u16, u8, Vec<u8>)> {
    if !packet.starts_with(ID) || u16::from_le_bytes([packet[8], packet[9]]) != OP_DMX {
        return None;
    }
    let port_address = u16::from(packet[15]) << 8 | u16::from(packet[14]);
    let length = usize::from(u16::from_be_bytes([packet[16], packet[17]]));
    let data = packet.get(DMX_HEADER_LENGTH..DMX_HEADER_LENGTH + length)?;
    Some((port_address, packet[12], data.to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumeton_engine::dmx::DmxAddress;

    /// DMX512 out (bit 7), DMX512 in (bit 6), MIDI out.
    const DMX_OUT: u8 = 0x80;
    const DMX_IN: u8 = 0x40;
    const MIDI_OUT: u8 = 0x81;
    const MAC: [u8; 6] = [0x00, 0x1a, 0x2b, 0x3c, 0x4d, 0x5e];

    #[test]
    fn a_poll_asks_with_protocol_14() {
        assert_eq!(
            art_poll(),
            [
                b'A', b'r', b't', b'-', b'N', b'e', b't', 0, 0x00, 0x20, 0, 14, 0, 0
            ]
        );
    }

    #[test]
    fn lumeton_answers_a_poll_as_a_controller_without_ports() {
        assert!(is_art_poll(&art_poll()));
        assert!(is_art_poll(&art_poll()[..12]));
        let reply = lumeton_poll_reply(Ipv4Addr::new(2, 0, 0, 1), 10_003);
        assert!(!is_art_poll(&reply));
        let read = read_art_poll_reply(&reply).unwrap();
        assert_eq!(
            (read.port_name.as_str(), read.long_name.as_str()),
            ("Lumeton", "Lumeton")
        );
        assert_eq!(read.output_ports, [None; PORTS_PER_REPLY]);
        assert_eq!(text(&reply[108..172]), "#0001 [0003] Lumeton sends DMX");
        assert_eq!(&reply[10..16], [2, 0, 0, 1, 0x36, 0x19]);
        assert_eq!((reply[200], reply[212]), (0x01, 0x08));
        assert_eq!(&reply[226..228], [0, 44]);
    }

    #[test]
    fn a_reply_names_the_port_address_of_each_dmx_output_port() {
        let packet = art_poll_reply_bytes(
            Ipv4Addr::new(2, 0, 0, 10),
            MAC,
            1,
            "Stage left",
            0x01,
            0x02,
            &[
                (DMX_OUT, 0x03),
                (DMX_IN, 0x04),
                (MIDI_OUT, 0x05),
                (DMX_OUT, 0x1F),
            ],
        );
        let reply = read_art_poll_reply(&packet).unwrap();
        assert_eq!(
            reply,
            ArtPollReply {
                mac_address: MacAddress::new(MAC),
                bind_index: 1,
                port_name: "Stage left".into(),
                long_name: "Simulated Node".into(),
                // Net 1, Sub-Net 2, Universe 3; only the low nibble of SwOut counts.
                output_ports: [Some(0x123), None, None, Some(0x12F)],
            }
        );
    }

    #[test]
    fn a_reply_of_207_bytes_is_read_and_a_shorter_one_or_another_packet_is_not() {
        let packet = art_poll_reply_bytes(Ipv4Addr::LOCALHOST, MAC, 0, "", 0, 0, &[(DMX_OUT, 0)]);
        let oldest = read_art_poll_reply(&packet[..207]).unwrap();
        assert_eq!(oldest.bind_index, 0);
        assert_eq!(oldest.output_ports, [Some(0), None, None, None]);
        assert_eq!(read_art_poll_reply(&packet[..206]), None);
        assert_eq!(read_art_poll_reply(&art_poll()), None);
        let no_mac = art_poll_reply_bytes(Ipv4Addr::LOCALHOST, [0; 6], 0, "", 0, 0, &[]);
        assert_eq!(read_art_poll_reply(&no_mac).unwrap().mac_address, None);
    }

    #[test]
    fn an_art_dmx_carries_all_512_channels_to_its_port_address_with_a_sequence_from_1_to_255() {
        let mut universe = DmxUniverse::new();
        universe.write_u8(DmxAddress::FIRST, 255);
        universe.write_u8(DmxAddress::LAST, 7);
        let mut packet = ArtDmxPacket::new(0x123);
        let bytes = packet.fill(&universe).to_vec();
        assert_eq!(bytes.len(), 530);
        assert_eq!(&bytes[10..18], [0, 14, 1, 0, 0x23, 0x01, 0x02, 0x00]);
        let (port_address, sequence, data) = read_art_dmx(&bytes).unwrap();
        assert_eq!((port_address, sequence), (0x123, 1));
        assert_eq!((data[0], data[511]), (255, 7));
        let sequences: Vec<u8> = (2..=256).map(|_| packet.fill(&universe)[12]).collect();
        assert_eq!(sequences[..2], [2, 3]);
        assert_eq!(sequences[sequences.len() - 2..], [255, 1]);
        packet.set_port_address(0x7FFF);
        assert_eq!(read_art_dmx(packet.fill(&universe)).unwrap().0, 0x7FFF);
    }
}
