//! Sends one universe to one port of an Art-Net node: an `ArtDmx` unicast per frame, at most 44 a
//! second. The node repeats the last frame on its DMX line by itself.

#![deny(
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "an Art-Net packet comes from any device in the network: no index and no cast may trust it"
)]

use super::art_net_discovery::ArtNetNodeLocation;
use super::art_net_packets::ArtDmxPacket;
use super::discovery::DeviceLocation;
use super::dmx_driver::{DmxDriver, DmxSendError, FrameRateMeter, NextSend};
use lumeton_engine::dmx::DmxUniverse;
use std::io;
use std::time::{Duration, Instant};

/// The most a DMX line carries according to Art-Net.
const MOST_FRAMES_PER_SECOND: u8 = 44;
const SHORTEST_FRAME_GAP: Duration =
    Duration::from_nanos(1_000_000_000 / MOST_FRAMES_PER_SECOND as u64);

pub(super) struct ArtNetPort {
    location: ArtNetNodeLocation,
    packet: ArtDmxPacket,
    rate: FrameRateMeter,
    next_frame_from: Instant,
}

impl ArtNetPort {
    pub(super) fn open(location: &ArtNetNodeLocation) -> Self {
        Self {
            location: location.clone(),
            packet: ArtDmxPacket::new(location.port_address),
            rate: FrameRateMeter::starting_at(MOST_FRAMES_PER_SECOND),
            next_frame_from: Instant::now(),
        }
    }
}

impl DmxDriver for ArtNetPort {
    fn frames_per_second(&self) -> u8 {
        self.rate.frames_per_second()
    }

    fn next_send(&self) -> NextSend {
        NextSend::WithEachNewFrameFrom(self.next_frame_from)
    }

    fn send(&mut self, universe: &DmxUniverse) -> Result<(), DmxSendError> {
        let packet = self.packet.fill(universe);
        match self.location.socket.send_to(packet, self.location.node) {
            Ok(_) => {}
            // The socket never waits. A full send buffer loses this frame, which does not mean the
            // node is gone.
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(()),
            Err(error) => return Err(error.into()),
        }
        let now = Instant::now();
        self.rate.count_frame(now);
        self.next_frame_from = now + SHORTEST_FRAME_GAP;
        Ok(())
    }

    /// The node may have a new IP address, Port-Address or interface; the next frame goes there.
    fn follow(&mut self, location: &DeviceLocation) -> bool {
        let DeviceLocation::ArtNetNode(location) = location else {
            return false;
        };
        self.packet.set_port_address(location.port_address);
        self.location = location.clone();
        true
    }

    /// The node would repeat the last frame forever, so it gets a frame of zeros.
    fn close(mut self: Box<Self>) {
        let packet = self.packet.fill(&DmxUniverse::new());
        // A node that cannot be reached has nothing to switch off.
        let _ = self.location.socket.send_to(packet, self.location.node);
    }
}

#[cfg(test)]
mod tests {
    use super::super::art_net_discovery::tests::SimulatedNode;
    use super::*;
    use lumeton_engine::dmx::DmxAddress;
    use std::net::{Ipv4Addr, UdpSocket};
    use std::sync::Arc;

    fn port_of(node: &SimulatedNode) -> ArtNetPort {
        ArtNetPort::open(&ArtNetNodeLocation {
            socket: Arc::new(UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap()),
            node: node.address(),
            port_address: 0x12,
        })
    }

    #[test]
    fn a_port_takes_a_new_frame_at_once_and_the_next_a_44th_of_a_second_later() {
        let node = SimulatedNode::new();
        let mut port = port_of(&node);
        let NextSend::WithEachNewFrameFrom(first) = port.next_send() else {
            panic!("an Art-Net port takes each new frame");
        };
        assert!(first <= Instant::now());
        let before_send = Instant::now();
        port.send(&DmxUniverse::new()).unwrap();
        let NextSend::WithEachNewFrameFrom(next) = port.next_send() else {
            panic!("an Art-Net port takes each new frame");
        };
        assert!(next >= before_send + SHORTEST_FRAME_GAP);
    }

    #[test]
    fn closing_a_port_sends_a_frame_of_zeros() {
        let node = SimulatedNode::new();
        let mut port = port_of(&node);
        let mut universe = DmxUniverse::new();
        universe.write_u8(DmxAddress::FIRST, 255);
        port.send(&universe).unwrap();
        assert_eq!(node.receive_dmx().2[0], 255);
        Box::new(port).close();
        let (port_address, _, channels) = node.receive_dmx();
        assert_eq!(port_address, 0x12);
        assert!(channels.iter().all(|&channel| channel == 0));
    }
}
