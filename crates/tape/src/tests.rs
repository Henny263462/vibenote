use super::*;
use std::time::Duration;

fn tone(path: &Path, seconds: f32) {
    let rate = 48_000_u32;
    let count = (rate as f32 * seconds) as u32;
    let mut data = Vec::new();
    data.extend(b"RIFF");
    data.extend((36 + count * 2).to_le_bytes());
    data.extend(b"WAVEfmt ");
    data.extend(16_u32.to_le_bytes());
    data.extend([1_u16, 1].iter().flat_map(|value| value.to_le_bytes()));
    data.extend([rate, rate * 2].iter().flat_map(|value| value.to_le_bytes()));
    data.extend([2_u16, 16].iter().flat_map(|value| value.to_le_bytes()));
    data.extend(b"data");
    data.extend((count * 2).to_le_bytes());
    data.extend((0..count).flat_map(|at| (((at as f32 * 0.0576).sin() * 16_000.) as i16).to_le_bytes()));
    std::fs::write(path, data).unwrap();
}

#[test]
#[ignore = "needs an audio device"]
fn records_and_plays_without_a_sound() {
    let folder = tempfile::tempdir().unwrap();
    let (from, to) = (folder.path().join("tone.wav"), folder.path().join("Töne 1.m4a"));
    tone(&from, 6.);
    std::fs::write(&to, b"").unwrap();
    let mut recorder = Recorder::new(Source::File(&from), &to).unwrap();
    let wait = |time| std::thread::sleep(Duration::from_millis(time));
    recorder.go();
    wait(1000);
    let level = recorder.level();
    assert!((0.4..0.6).contains(&level), "{level}");
    recorder.rest();
    wait(1000);
    recorder.go();
    wait(1000);
    assert!(!recorder.is_broken());
    let long = recorder.finish().unwrap();
    assert!((1.9..2.3).contains(&long), "{long}");
    let real = length(&to).unwrap();
    assert!((real - long).abs() < 0.3, "{real} {long}");
    let player = Player::open(&to, true).unwrap();
    assert!((player.long - long).abs() < 0.3);
    assert!(!player.is_on());
    player.seek(1.);
    player.go();
    wait(500);
    assert!(player.is_on() && (1.2..1.8).contains(&player.at()), "{}", player.at());
    player.pace(2.);
    wait(800);
    assert!(!player.is_on() && player.at() > player.long - 0.2, "{} {}", player.at(), player.long);
}

#[test]
#[ignore = "needs an audio device"]
fn listens_all_the_time() {
    let folder = tempfile::tempdir().unwrap();
    let (from, to) = (folder.path().join("tone.wav"), folder.path().join("a.m4a"));
    tone(&from, 12.);
    std::fs::write(&to, b"").unwrap();
    let mut recorder = Recorder::new(Source::File(&from), &to).unwrap();
    recorder.go();
    for turn in 0..160 {
        std::thread::sleep(Duration::from_millis(50));
        let level = recorder.level();
        if turn % 40 == 39 {
            assert_eq!(level > 0.3, recorder.is_on(), "{turn} {level}");
            if recorder.is_on() { recorder.rest() } else { recorder.go() }
        }
    }
    let long = recorder.finish().unwrap();
    assert!((3.5..4.5).contains(&long), "{long}");
}
