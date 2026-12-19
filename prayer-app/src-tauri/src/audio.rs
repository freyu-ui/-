use std::error::Error;
use std::path::Path;
use std::process::Command;

/// تشغيل الأذان من المسار المحدد.
///
/// لا يتم إيقاف صوت النظام أو اعتراض المايكروفون أو إيقاف المكالمات؛
/// فقط يتم تشغيل ملف الصوت عبر مخرج الصوت العادي للنظام.
pub fn play_adhan(path: &Path) -> Result<(), Box<dyn Error>> {
    if !path.exists() {
        return Err(format!("Audio file not found: {:?}", path).into());
    }

    if try_rodio(path).is_ok() {
        return Ok(());
    }

    if try_command("paplay", &[path.to_str().unwrap_or("")]).is_ok() {
        return Ok(());
    }

    if try_command("aplay", &[path.to_str().unwrap_or("")]).is_ok() {
        return Ok(());
    }

    let _ = try_command(
        "notify-send",
        &["صلاة", "حان وقت الصلاة"],
    );

    Err("All audio methods failed".into())
}

fn try_rodio(path: &Path) -> Result<(), Box<dyn Error>> {
    use rodio::{Decoder, OutputStream, Sink};

    let (_stream, stream_handle) = OutputStream::try_default()?;
    let sink = Sink::try_new(&stream_handle)?;

    let file = std::fs::File::open(path)?;
    let source = Decoder::new(std::io::BufReader::new(file))?;

    sink.append(source);
    sink.sleep_until_end();

    Ok(())
}

fn try_command(cmd: &str, args: &[&str]) -> Result<(), Box<dyn Error>> {
    let status = Command::new(cmd)
        .args(args)
        .status()?;

    if status.success() {
        Ok(())
    } else {
        Err(format!("{} failed", cmd).into())
    }
}