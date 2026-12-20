use serde_json::{json, Value};

use crate::{no_args, Command, CommandError, Group, Session, READ};

fn version(_: &mut Session, _: &Value) -> Result<Value, CommandError> {
    Ok(json!({"app": frg_core::ENGINE_NAME, "version": frg_io::APP_VERSION, "engine": {"name": frg_io::ENGINE_PACK, "version": frg_io::engine_version()}}))
}

pub(crate) fn commands() -> Vec<Command> {
    vec![Command {
        id: "system.version",
        mcp: "system_version",
        group: Group::System,
        label: "Engine Version",
        description: "The engine's name, FormRig's version and the form3d engine pack version. Use it to confirm the engine is reachable before other calls.",
        keys: &[],
        hints: READ,
        schema: no_args,
        run: version,
    }]
}
