use regex::Regex;
use serde::Serialize;
use std::{
    collections::HashMap,
    fs::{read_dir, read_to_string, write},
    path::PathBuf,
    str::FromStr,
    sync::LazyLock,
};

const SYSFS_CPU_DIR: &str = "/sys/devices/system/cpu/";
static CPU_PATTERN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^cpu[0-9]+$").unwrap());

#[derive(Debug, Eq, Hash, PartialEq, PartialOrd, Copy, Clone)]
enum PossibleGovernors {
    Performance,
    Powersave,
    Mixed,
}

impl PossibleGovernors {
    pub fn next(value: Self) -> Self {
        match value {
            Self::Performance => Self::Powersave,
            Self::Powersave => Self::Performance,
            _ => Self::Powersave,
        }
    }
}

impl AsRef<str> for PossibleGovernors {
    fn as_ref(&self) -> &str {
        match self {
            PossibleGovernors::Performance => "performance",
            PossibleGovernors::Powersave => "powersave",
            PossibleGovernors::Mixed => "mixed",
        }
    }
}

impl FromStr for PossibleGovernors {
    type Err = String;
    fn from_str(gov_str: &str) -> Result<Self, Self::Err> {
        match gov_str {
            "performance" => Ok(PossibleGovernors::Performance),
            "powersave" => Ok(PossibleGovernors::Powersave),
            _ => Err(format!("Cannot match {} to an existing governor", gov_str)),
        }
    }
}

enum Command {
    GetGovernor,
    SetGovernor,
    ToggleGovernor,
}

impl FromStr for Command {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "get-governor" => Ok(Command::GetGovernor),
            "set-governor" => Ok(Command::SetGovernor),
            "toggle-governor" => Ok(Command::ToggleGovernor),
            _ => Err(format!("Cannot match {} to an existing command", s)),
        }
    }
}

struct GovernorVerdict {
    main: PossibleGovernors,
    percpu: HashMap<String, PossibleGovernors>,
}

#[derive(Serialize)]
struct Output {
    text: String,
    tooltip: String,
}

impl From<GovernorVerdict> for Output {
    fn from(value: GovernorVerdict) -> Self {
        let mut items: Vec<_> = value.percpu.iter().collect();
        items.sort_by_key(|(cpu, _)| {
            cpu.strip_prefix("cpu")
                .and_then(|n| n.parse::<u32>().ok())
                .unwrap_or(0)
        });
        let tooltip = items
            .into_iter()
            .map(|(cpu, gov)| format!("{} : {}", cpu, gov.as_ref()))
            .collect::<Vec<String>>()
            .join("\n");
        Self {
            text: value.main.as_ref().to_string(),
            tooltip
        }
    }
}

fn get_governor_paths() -> Result<HashMap<String, PathBuf>, String> {
    let mut cpu_to_scaling_map: HashMap<String, PathBuf> = HashMap::new();
    let dir = read_dir(SYSFS_CPU_DIR)
        .map_err(|err| format!("Error when opening {} directory: {}", SYSFS_CPU_DIR, err))?;
    for dir_entry_res in dir {
        let entry = dir_entry_res.map_err(|err| format!("Failed to parse dir entry {}", err))?;

        let cpu_name_path = entry.file_name();
        let cpu_name = cpu_name_path.to_string_lossy();

        let entry_type = entry
            .file_type()
            .map_err(|err| format!("Failed to parse dir entry {}: {}", cpu_name, err))?;

        if !entry_type.is_dir() || !CPU_PATTERN.is_match(&cpu_name) {
            continue;
        }

        let governor_file_path = entry.path().join("cpufreq/scaling_governor");
        cpu_to_scaling_map.insert(cpu_name.to_string(), governor_file_path);
    }
    return Ok(cpu_to_scaling_map);
}

fn set_governor(governor: PossibleGovernors) -> Result<(), String> {
    let cpu_to_scaling_map = get_governor_paths()?;
    let govstr = governor.as_ref();
    for (_, governor_file_path) in cpu_to_scaling_map {
        write(&governor_file_path, govstr).map_err(|err| {
            format!(
                "Failed to write {} to {} : {}",
                govstr,
                governor_file_path.to_string_lossy(),
                err
            )
        })?;
    }
    Ok(())
}

fn get_governor() -> Result<GovernorVerdict, String> {
    let cpu_to_scaling_map = get_governor_paths()?;
    let mut percpu_gov: HashMap<String, PossibleGovernors> = HashMap::new();

    let mut current_majority_gov: Option<PossibleGovernors> = None;

    for (cpu_name, governor_file_path) in cpu_to_scaling_map {
        let cpu_current_governor = read_to_string(&governor_file_path)
            .map_err(|err| {
                format!(
                    "Failed to read file {}: {}",
                    governor_file_path.to_string_lossy(),
                    err
                )
            })?
            .trim()
            .to_string();

        let cpu_current_governor = PossibleGovernors::from_str(&cpu_current_governor)?;

        match current_majority_gov {
            Some(ref major) => {
                if cpu_current_governor != *major {
                    current_majority_gov = Some(PossibleGovernors::Mixed);
                }
            }
            None => current_majority_gov = Some(cpu_current_governor),
        }
        percpu_gov.insert(String::from(cpu_name), cpu_current_governor);
    }
    Ok(GovernorVerdict {
        main: current_majority_gov.unwrap_or(PossibleGovernors::Mixed),
        percpu: percpu_gov,
    })
}

fn get_majority_governor(verdict: &GovernorVerdict) -> Result<PossibleGovernors, String> {
    let count_per_gov = verdict.percpu.iter().fold(
        HashMap::<PossibleGovernors, u32>::new(),
        |mut map, (_, cpu_governor)| {
            *map.entry(*cpu_governor).or_insert(0) += 1;
            map
        },
    );

    let mut current_max_gov_opt: Option<PossibleGovernors> = None;
    let current_max = 0;
    for (key, value) in count_per_gov {
        if value > current_max {
            current_max_gov_opt = Some(key);
        } else if value == current_max {
            let current_max_gov = current_max_gov_opt
                .ok_or("logic error in get_majority_governor: null value where it should not be")?;
            if current_max_gov == key {
                return Err(String::from(
                    "logic error in get_majority_governor: same governor twice",
                ));
            } else if key > current_max_gov {
                current_max_gov_opt = Some(key)
            }
        }
    }
    current_max_gov_opt.ok_or(String::from(
        "Should not be none, as it implies 0 online CPUs !",
    ))
}

fn toggle_governor() -> Result<(), String> {
    let ground_truth = get_governor()?;
    let governor = get_majority_governor(&ground_truth)?;
    set_governor(PossibleGovernors::next(governor))
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let cmd_str = args.get(1).ok_or(String::from("First arg must exist"))?;
    let command = Command::from_str(cmd_str)?;

    let output: String = match command {
        Command::GetGovernor => {
            let governor_verdict = get_governor()?;
            let output = Output::from(governor_verdict);
            serde_json::to_string(&output)
                .map_err(|err| format!("Error when serializing output to json {}", err))?
        }
        Command::SetGovernor => {
            let setgov_arg = args.get(2).ok_or(String::from(
                "Second arg must be set if command is set-governor",
            ))?;
            let governor = PossibleGovernors::from_str(&setgov_arg)?;
            set_governor(governor)?;
            format!("Sucessfully updated governor to {}", governor.as_ref())
        }
        Command::ToggleGovernor => {
            toggle_governor()?;
            format!("Sucessfully toggled governor")
        }
    };

    print!("{}", output);
    return Ok(());
}
