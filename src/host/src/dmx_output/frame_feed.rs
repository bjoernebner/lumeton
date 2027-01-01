//! The way of the newest DMX frame from the frame thread to the output threads: a triple buffer
//! with every universe of the stage, and a wake-up for each output thread. The frame thread never
//! waits.

use lumeton_engine::dmx::{DmxUniverse, DmxUniverses, StageUniverses, UniverseNumber};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::Thread;
use triple_buffer::{Input, Output, triple_buffer};

/// `number` tells a reader whether the frame is new. 0 is the empty buffer.
#[derive(Clone)]
struct DmxFrame {
    number: u64,
    universes: DmxUniverses,
}

/// What the engine thread changes at the frame thread's end. The replaced parts come back, to be
/// freed on the engine thread.
enum FeedChange {
    OutputThreads(Arc<[Thread]>),
    /// For other universes.
    Buffer(Input<DmxFrame>),
}

/// The frame thread's end.
pub(crate) struct DmxFrameWriter {
    newest: Input<DmxFrame>,
    frames_published: u64,
    output_threads: Arc<[Thread]>,
    changes: Receiver<FeedChange>,
    retired: Sender<FeedChange>,
}

/// An output thread's end, for one universe. The lock is only between the output threads; the frame
/// thread never takes it.
#[derive(Clone)]
pub(super) struct DmxFrameReader {
    newest: Arc<Mutex<Output<DmxFrame>>>,
    universe: UniverseNumber,
}

/// The engine thread's end. It names the output threads to wake, hands out readers and replaces the
/// buffer when the stage has other universes.
pub(super) struct DmxFrameFeed {
    universes: StageUniverses,
    newest: Arc<Mutex<Output<DmxFrame>>>,
    changes: Sender<FeedChange>,
    retired: Receiver<FeedChange>,
}

fn frame_buffer(universes: &StageUniverses) -> (Input<DmxFrame>, Arc<Mutex<Output<DmxFrame>>>) {
    let (newest_in, newest_out) = triple_buffer(&DmxFrame {
        number: 0,
        universes: DmxUniverses::new(universes),
    });
    (newest_in, Arc::new(Mutex::new(newest_out)))
}

pub(super) fn dmx_frame_feed() -> (DmxFrameWriter, DmxFrameFeed) {
    let universes = StageUniverses::first_only();
    let (newest_in, newest_out) = frame_buffer(&universes);
    let (changes_tx, changes_rx) = mpsc::channel();
    let (retired_tx, retired_rx) = mpsc::channel();
    (
        DmxFrameWriter {
            newest: newest_in,
            frames_published: 0,
            output_threads: Arc::from(Vec::new()),
            changes: changes_rx,
            retired: retired_tx,
        },
        DmxFrameFeed {
            universes,
            newest: newest_out,
            changes: changes_tx,
            retired: retired_rx,
        },
    )
}

impl DmxFrameWriter {
    /// Copies the frame into the buffer and wakes the output threads, without waiting or
    /// allocating. If stage and buffer briefly differ in their universes, only the common ones are
    /// copied.
    pub(crate) fn publish(&mut self, universes: &DmxUniverses) {
        while let Ok(change) = self.changes.try_recv() {
            let replaced = match change {
                FeedChange::OutputThreads(output_threads) => FeedChange::OutputThreads(
                    std::mem::replace(&mut self.output_threads, output_threads),
                ),
                FeedChange::Buffer(newest) => {
                    FeedChange::Buffer(std::mem::replace(&mut self.newest, newest))
                }
            };
            // Fails only when the engine thread is gone and the process is ending.
            let _ = self.retired.send(replaced);
        }
        self.frames_published += 1;
        let frame = self.newest.input_buffer_mut();
        frame.number = self.frames_published;
        frame.universes.copy_from(universes);
        self.newest.publish();
        for thread in self.output_threads.iter() {
            thread.unpark();
        }
    }
}

impl DmxFrameReader {
    /// Copies the reader's universe and returns the number of the frame. While the buffer is empty
    /// it returns 0 and leaves `universe` as it is.
    pub(super) fn newest(&self, universe: &mut DmxUniverse) -> u64 {
        // A poisoned buffer still holds whole frames, and the panic ends the host anyway.
        let mut newest = self.newest.lock().unwrap_or_else(PoisonError::into_inner);
        let frame = newest.read();
        match frame.universes.universe(self.universe) {
            Some(rendered) if frame.number > 0 => {
                universe.clone_from(rendered);
                frame.number
            }
            _ => 0,
        }
    }
}

impl DmxFrameFeed {
    pub(super) fn universes(&self) -> &StageUniverses {
        &self.universes
    }

    /// Replaces the buffer. Existing readers get no more frames, so every output thread needs a new
    /// one.
    pub(super) fn set_universes(&mut self, universes: StageUniverses) {
        let (newest_in, newest_out) = frame_buffer(&universes);
        self.universes = universes;
        self.newest = newest_out;
        self.send(FeedChange::Buffer(newest_in));
    }

    pub(super) fn reader(&self, universe: UniverseNumber) -> DmxFrameReader {
        DmxFrameReader {
            newest: Arc::clone(&self.newest),
            universe,
        }
    }

    pub(super) fn wake(&self, output_threads: Vec<Thread>) {
        self.send(FeedChange::OutputThreads(Arc::from(output_threads)));
    }

    fn send(&self, change: FeedChange) {
        // Frees what the frame thread gave back.
        while self.retired.try_recv().is_ok() {}
        // Fails only when the frame thread is gone, and then nothing reads the change.
        let _ = self.changes.send(change);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumeton_engine::dmx::DmxAddress;

    fn stage_universes(numbers: &[i32]) -> StageUniverses {
        let numbers: Vec<_> = numbers
            .iter()
            .map(|number| UniverseNumber::try_from(*number).unwrap())
            .collect();
        StageUniverses::try_from(numbers).unwrap()
    }

    /// Each universe has its byte on the first channel.
    fn universes(numbers: &[i32], first_channels: &[u8]) -> DmxUniverses {
        let numbers = stage_universes(numbers);
        let mut universes = DmxUniverses::new(&numbers);
        for (number, byte) in numbers.iter().zip(first_channels) {
            let universe = universes.universe_mut(number).unwrap();
            universe.write_u8(DmxAddress::FIRST, *byte);
        }
        universes
    }

    #[test]
    fn a_reader_gets_the_newest_frame_and_its_number() {
        let (mut writer, feed) = dmx_frame_feed();
        let reader = feed.reader(UniverseNumber::FIRST);
        let mut read = DmxUniverse::new();
        assert_eq!(reader.newest(&mut read), 0);
        for byte in [10, 20, 30] {
            writer.publish(&universes(&[1], &[byte]));
        }
        // Two output threads can read the same frame.
        let second_reader = reader.clone();
        assert_eq!(reader.newest(&mut read), 3);
        assert_eq!(read.channel(DmxAddress::FIRST), 30);
        assert_eq!(second_reader.newest(&mut read), 3);
    }

    #[test]
    fn each_reader_gets_its_universe_and_keeps_its_bytes_until_a_new_buffer_has_a_frame() {
        let (mut writer, mut feed) = dmx_frame_feed();
        let first = feed.reader(UniverseNumber::FIRST);
        let mut read = DmxUniverse::new();
        writer.publish(&universes(&[1], &[10]));
        assert_eq!(first.newest(&mut read), 1);

        // With a gap in the numbers.
        feed.set_universes(stage_universes(&[1, 7]));
        let first = feed.reader(UniverseNumber::FIRST);
        let seventh = feed.reader(UniverseNumber::try_from(7).unwrap());
        assert_eq!(first.newest(&mut read), 0);
        assert_eq!(read.channel(DmxAddress::FIRST), 10);

        writer.publish(&universes(&[1, 7], &[20, 30]));
        assert_eq!(first.newest(&mut read), 2);
        assert_eq!(read.channel(DmxAddress::FIRST), 20);
        assert_eq!(seventh.newest(&mut read), 2);
        assert_eq!(read.channel(DmxAddress::FIRST), 30);

        // A frame of another stage: the buffer has no universe 2, and universe 7 keeps its place.
        writer.publish(&universes(&[2, 7], &[40, 50]));
        assert_eq!(first.newest(&mut read), 3);
        assert_eq!(seventh.newest(&mut read), 3);
        assert_eq!(read.channel(DmxAddress::FIRST), 50);
    }

    #[test]
    fn publishing_wakes_the_output_threads_it_was_told_about() {
        let (mut writer, feed) = dmx_frame_feed();
        let reader = feed.reader(UniverseNumber::FIRST);
        let (woken_tx, woken_rx) = mpsc::channel();
        let output_thread = std::thread::spawn(move || {
            let mut universe = DmxUniverse::new();
            while reader.newest(&mut universe) == 0 {
                std::thread::park();
            }
            woken_tx.send(universe.channel(DmxAddress::FIRST)).unwrap();
        });
        feed.wake(vec![output_thread.thread().clone()]);
        writer.publish(&universes(&[1], &[255]));
        assert_eq!(
            woken_rx
                .recv_timeout(std::time::Duration::from_secs(5))
                .unwrap(),
            255
        );
        output_thread.join().unwrap();
    }
}
