fn nyxgui_commands(commands: &mut Vec<&'static str>) {
    if !commands.contains(&"nyx") {
        commands.push("nyx");
    }
}
