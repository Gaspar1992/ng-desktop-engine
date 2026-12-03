use std::process::{Child, Command, Stdio};

pub(super) fn spawn_inhibitor(keep_display: bool) -> Option<Child> {
    let flag = if keep_display { "-d" } else { "-i" };
    Command::new("caffeinate")
        .arg(flag)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}
