use crate::stored;
use anyhow::{Result, bail};
use std::path::Path;
use std::time::{Duration, Instant};
use windows::Foundation::TimeSpan;
use windows::Media::Core::{MediaSource, MediaSourceState};
use windows::Media::Playback::{MediaPlaybackState, MediaPlayer};

const PATIENCE: Duration = Duration::from_secs(8);

fn span(seconds: f32) -> TimeSpan {
    TimeSpan { Duration: (seconds.max(0.) as f64 * 1e7) as i64 }
}

fn seconds(span: TimeSpan) -> f32 {
    (span.Duration as f64 / 1e7) as f32
}

pub fn length(path: &Path) -> Option<f32> {
    let info = stored(path).ok()?.Properties().ok()?.GetMusicPropertiesAsync().ok()?.join().ok()?;
    Some(seconds(info.Duration().ok()?)).filter(|length| *length > 0.)
}

pub struct Player {
    inner: MediaPlayer,
    pub long: f32,
}

impl Player {
    pub fn open(path: &Path, silent: bool) -> Result<Self> {
        let inner = MediaPlayer::new()?;
        inner.SetAutoPlay(false)?;
        inner.SetIsMuted(silent)?;
        inner.CommandManager()?.SetIsEnabled(false)?;
        let source = MediaSource::CreateFromStorageFile(&stored(path)?)?;
        inner.SetSource(&source)?;
        let start = Instant::now();
        loop {
            let state = source.State()?;
            let long = seconds(inner.PlaybackSession()?.NaturalDuration()?);
            if state == MediaSourceState::Opened && long > 0. {
                return Ok(Self { inner, long });
            }
            if state == MediaSourceState::Failed || start.elapsed() > PATIENCE {
                bail!("{}", vibenote_lang::t("This recording cannot be played."));
            }
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    pub fn go(&self) {
        let _ = self.inner.Play();
    }

    pub fn rest(&self) {
        let _ = self.inner.Pause();
    }

    pub fn is_on(&self) -> bool {
        self.inner.PlaybackSession().and_then(|now| now.PlaybackState()).is_ok_and(|state| state != MediaPlaybackState::Paused)
    }

    pub fn at(&self) -> f32 {
        self.inner.PlaybackSession().and_then(|now| now.Position()).map_or(0., seconds).min(self.long)
    }

    pub fn seek(&self, at: f32) {
        let _ = self.inner.PlaybackSession().and_then(|now| now.SetPosition(span(at.min(self.long))));
    }

    pub fn pace(&self, pace: f32) {
        let _ = self.inner.PlaybackSession().and_then(|now| now.SetPlaybackRate(pace as f64));
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.inner.Close();
    }
}
