fn nyxrecorder_commands(commands: &mut Vec<&'static str>) {
    if !commands.contains(&"nyxrec") {
        commands.push("nyxrec");
    }
}
