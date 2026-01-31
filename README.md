# What ?

Dumb program that manages cpu governors on linux systems with cpufreq support. Only supports
powersave of performance for sake of simplicity. Can be extended to support more modes reasonably
easily.

Three commands :
- get-governor : outputs json in the following format (tailored for waybar usage)

```json
{
	"text": "performance|powersave|mixed",
	"tooltip": "cpu1: performance\ncpu2: powersave\n...",
}
```
- set-governor <governor> : sets the governor for all cpus to the given governor (powersave or
  performance).
- toggle-governor : toggles between powersave and performance for all cpus.

# How...

## Does it work ?

Reads and writes in '/sys/devices/system/cpu/cpu*/cpufreq/scaling_governor' files. Writing requires
root access so run as root, setup sudo, or use setuid. The justfile includes a target to setup
setuid.

I tried to keep dependencies minimal, only depends on serde / serde_json for json serialization. I
also depends on regex, but since it's used to match on a very simple pattern "cpu[0-9]+", it could
easily be manually implemented if needed, I just didn't want to do it at the time.

## Do I build it ?

Any stable rust toolchain should work. cargo build --release works, but if you want to quickly
install the setuid version to `${HOME}/.local/bin`, just run `just` (requires just + jq).

# How can I use it with waybar ?

Add a custom module with the following configuration :
```json
	"custom/governor": {
		"exec": "governor_mgr get-governor",
		"interval": 5,
		"format": "󰓅 {}",
		"tooltip": true,
		"return-type": "json",
		"on-click": "governor_mgr toggle-governor"
	},
```

The format icon assumes you have installed `fonts-materialdesignicons-webfont` (debian package
name).

# Mandatory rocket emoji 🚀
