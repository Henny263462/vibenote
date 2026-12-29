use crate::stored;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Foundation::TypedEventHandler;
use windows::Media::Audio::{
    AudioDeviceNodeCreationStatus, AudioFileNodeCreationStatus, AudioFileOutputNode, AudioFrameOutputNode, AudioGraph, AudioGraphCreationStatus,
    AudioGraphSettings, IAudioNode,
};
use windows::Media::Capture::MediaCategory;
use windows::Media::MediaProperties::{AudioEncodingQuality, MediaEncodingProfile};
use windows::Media::Render::AudioRenderCategory;
use windows::Media::{AudioBufferAccessMode, AudioFrame};
use windows::Win32::System::WinRT::IMemoryBufferByteAccess;
use windows::core::{Interface, Ref};

pub enum Source<'a> {
    Mic,
    File(&'a Path),
}

#[derive(Debug)]
pub enum Fault {
    Missing,
    Blocked,
    Other(String),
}

impl From<windows::core::Error> for Fault {
    fn from(error: windows::core::Error) -> Self {
        Self::Other(error.message())
    }
}

pub struct Recorder {
    graph: AudioGraph,
    out: AudioFileOutputNode,
    ear: AudioFrameOutputNode,
    broken: Arc<AtomicBool>,
    rate: f64,
    on: bool,
}

fn source_node(graph: &AudioGraph, source: Source) -> Result<IAudioNode, Fault> {
    match source {
        Source::Mic => {
            let made = graph.CreateDeviceInputNodeAsync(MediaCategory::Media)?.join()?;
            match made.Status()? {
                AudioDeviceNodeCreationStatus::Success => Ok(made.DeviceInputNode()?.cast()?),
                AudioDeviceNodeCreationStatus::AccessDenied => Err(Fault::Blocked),
                AudioDeviceNodeCreationStatus::DeviceNotAvailable => Err(Fault::Missing),
                other => Err(Fault::Other(format!("{other:?}"))),
            }
        }
        Source::File(path) => {
            let made = graph.CreateFileInputNodeAsync(&stored(path)?)?.join()?;
            let speaker = graph.CreateDeviceOutputNodeAsync()?.join()?.DeviceOutputNode()?;
            speaker.SetOutgoingGain(0.)?;
            made.FileInputNode()?.AddOutgoingConnection(&speaker)?;
            match made.Status()? {
                AudioFileNodeCreationStatus::Success => Ok(made.FileInputNode()?.cast()?),
                other => Err(Fault::Other(format!("{other:?}"))),
            }
        }
    }
}

impl Recorder {
    pub fn new(source: Source, path: &Path) -> Result<Self, Fault> {
        let made = AudioGraph::CreateAsync(&AudioGraphSettings::Create(AudioRenderCategory::Other)?)?.join()?;
        match made.Status()? {
            AudioGraphCreationStatus::Success => {}
            AudioGraphCreationStatus::DeviceNotAvailable => return Err(Fault::Missing),
            other => return Err(Fault::Other(format!("{other:?}"))),
        }
        let graph = made.Graph()?;
        let input = source_node(&graph, source)?;
        let profile = MediaEncodingProfile::CreateM4a(AudioEncodingQuality::Medium)?;
        let made = graph.CreateFileOutputNodeWithFileProfileAsync(&stored(path)?, &profile)?.join()?;
        if made.Status()? != AudioFileNodeCreationStatus::Success {
            return Err(Fault::Other(format!("{:?}", made.Status()?)));
        }
        let (out, ear) = (made.FileOutputNode()?, graph.CreateFrameOutputNode()?);
        let input: windows::Media::Audio::IAudioInputNode = input.cast()?;
        input.AddOutgoingConnection(&out)?;
        input.AddOutgoingConnection(&ear)?;
        let rate = graph.EncodingProperties()?.SampleRate()?.max(1) as f64;
        let broken = Arc::new(AtomicBool::new(false));
        let flag = broken.clone();
        graph.UnrecoverableErrorOccurred(&TypedEventHandler::new(move |_: Ref<AudioGraph>, _| {
            flag.store(true, Ordering::Relaxed);
            Ok(())
        }))?;
        Ok(Self { graph, out, ear, broken, rate, on: false })
    }

    pub fn go(&mut self) {
        self.on = self.on || self.graph.Start().is_ok();
    }

    pub fn rest(&mut self) {
        self.on = self.on && self.graph.Stop().is_err();
    }

    pub fn is_on(&self) -> bool {
        self.on
    }

    pub fn is_broken(&self) -> bool {
        self.broken.load(Ordering::Relaxed)
    }

    pub fn at(&self) -> f32 {
        let count = self.graph.CompletedQuantumCount().unwrap_or(0) as f64;
        (count * self.graph.SamplesPerQuantum().unwrap_or(0) as f64 / self.rate) as f32
    }

    pub fn level(&self) -> f32 {
        self.ear.GetFrame().and_then(|frame| peak(&frame)).unwrap_or(0.)
    }

    pub fn finish(mut self) -> Result<f32, Fault> {
        self.rest();
        let ended = self.out.FinalizeAsync()?.join()?;
        let at = self.at();
        let _ = self.graph.Close();
        if ended == windows::Media::Transcoding::TranscodeFailureReason::None { Ok(at) } else { Err(Fault::Other(format!("{ended:?}"))) }
    }
}

fn peak(frame: &AudioFrame) -> windows::core::Result<f32> {
    let buffer = frame.LockBuffer(AudioBufferAccessMode::Read)?;
    let held = buffer.CreateReference()?;
    let bytes: IMemoryBufferByteAccess = held.cast()?;
    let (mut start, mut room) = (std::ptr::null_mut(), 0);
    unsafe { bytes.GetBuffer(&mut start, &mut room)? };
    let count = buffer.Length()?.min(room) as usize;
    let loudest = if start.is_null() {
        0.
    } else {
        let data = unsafe { std::slice::from_raw_parts(start, count) };
        data.as_chunks::<4>().0.iter().map(|four| f32::from_le_bytes(*four).abs()).fold(0., f32::max)
    };
    held.Close()?;
    buffer.Close()?;
    Ok(loudest.min(1.))
}
