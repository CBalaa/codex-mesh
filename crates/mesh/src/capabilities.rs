//! Operator-configured resources are advertised, never centrally scheduled.
use crate::appserver::AppServer;
use serde_json::{Value, json};
use std::time::Duration;

pub fn memory() -> Value {
    let text = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let read = |field: &str| {
        text.lines()
            .find(|line| line.starts_with(field))
            .and_then(|line| line.split_whitespace().nth(1))
            .and_then(|n| n.parse::<u64>().ok())
            .map(|n| n.saturating_mul(1024))
    };
    json!({"total_bytes":read("MemTotal:"),"available_bytes":read("MemAvailable:")})
}

async fn version(program: &str, args: &[&str]) -> Value {
    match tokio::time::timeout(
        Duration::from_secs(3),
        tokio::process::Command::new(program)
            .args(args)
            .kill_on_drop(true)
            .output(),
    )
    .await
    {
        Ok(Ok(output)) if output.status.success() => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            json!(
                stdout
                    .lines()
                    .next()
                    .or_else(|| stderr.lines().next())
                    .unwrap_or("")
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(256)
                    .collect::<String>()
            )
        }
        _ => Value::Null,
    }
}

pub async fn discover(
    app: &AppServer,
    codex: &str,
    tags: &[String],
    allowed: &[std::path::PathBuf],
    max_agents: usize,
    max_turns: usize,
) -> Value {
    let os_release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let os_name = os_release
        .lines()
        .find_map(|line| line.strip_prefix("PRETTY_NAME="))
        .map(|v| v.trim_matches('"'))
        .unwrap_or(std::env::consts::OS);
    let cpu = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let cpu_model = cpu.lines().find_map(|line| {
        line.strip_prefix("model name")
            .and_then(|v| v.split_once(':').map(|(_, value)| value.trim()))
    });
    let accelerators=std::fs::read_dir("/sys/class/drm").into_iter().flatten().filter_map(Result::ok)
        .filter(|entry|entry.file_name().to_string_lossy().starts_with("card") && !entry.file_name().to_string_lossy().contains('-'))
        .map(|entry|json!({"device":entry.file_name().to_string_lossy(),"vendor":std::fs::read_to_string(entry.path().join("device/vendor")).ok().map(|s|s.trim().to_owned()),"status":"hardware_descriptor_only"})).collect::<Vec<_>>();
    let (python, node, rust, codex_version) = tokio::join!(
        version("python3", &["--version"]),
        version("node", &["--version"]),
        version("rustc", &["--version"]),
        version(codex, &["--version"])
    );
    let models=match app.call_with_timeout("model/list",json!({"includeHidden":false}),Duration::from_secs(10)).await {
        Ok(result)=>Value::Array(result["data"].as_array().into_iter().flatten().map(|model|json!({"id":model["id"],"model":model["model"],"display_name":model["displayName"],"supported_reasoning_efforts":model["supportedReasoningEfforts"]})).collect()),
        Err(_)=>Value::Null,
    };
    json!({"os":std::env::consts::OS,"os_name":os_name,"arch":std::env::consts::ARCH,
        "cpus":std::thread::available_parallelism().map(|n|n.get()).unwrap_or(1),"cpu_model":cpu_model,
        "memory":memory(),"accelerators":accelerators,"accelerator_runtime_status":"not_probed",
        "software":{"python":python,"node":node,"rust":rust,"codex":codex_version},"available_models":models,
        "capability_tags":tags,"allowed_directories":allowed,"max_agents":max_agents,"max_concurrent_turns":max_turns,
        "native_app_server":true,"native_mesh_capabilities":app.initialization()["meshCapabilities"]})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn memory_descriptor_reports_bytes_without_reading_private_configuration() {
        let value = memory();
        if cfg!(target_os = "linux") {
            assert!(value["total_bytes"].as_u64().unwrap() > 0);
        }
    }
}
