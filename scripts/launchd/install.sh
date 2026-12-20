#!/bin/sh
# Install two user launchd agents that keep ~/.loker fresh (macOS, no sudo):
#   local.loker.ingest-daily  `loker ingest --all` at 04:00
#   local.loker.ingest-fast   `loker ingest --all --no-discovered` every 3 hours
# launchd runs a calendar job missed while the Mac slept when it wakes, and
# never starts a job again while its last run is still going.
# Stop and remove both: ~/.loker/bin/loker-refresh.sh stop
set -eu

here=$(cd "$(dirname "$0")" && pwd)
loker=$(command -v loker) || {
    echo "loker is not on PATH (cargo install --locked --path crates/loker)" >&2
    exit 1
}
bin="$HOME/.loker/bin"
agents="$HOME/Library/LaunchAgents"
label=local.loker.ingest
path="$(dirname "$loker"):/usr/bin:/bin:/usr/sbin:/sbin"

mkdir -p "$bin" "$agents" "$HOME/.loker/logs"
cp "$here/loker-refresh.sh" "$bin/loker-refresh.sh"
chmod +x "$bin/loker-refresh.sh"

# $1 job, $2 the StartCalendarInterval value
plist() {
    cat <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>$label-$1</string>
  <key>ProgramArguments</key>
  <array>
    <string>/bin/sh</string>
    <string>$bin/loker-refresh.sh</string>
    <string>$1</string>
  </array>
  <key>EnvironmentVariables</key>
  <dict>
    <key>PATH</key><string>$path</string>
    <key>HOME</key><string>$HOME</string>
  </dict>
  <key>StartCalendarInterval</key>
  $2
  <key>ProcessType</key><string>Background</string>
  <key>LowPriorityIO</key><true/>
  <key>StandardOutPath</key><string>$HOME/.loker/logs/launchd-$1.log</string>
  <key>StandardErrorPath</key><string>$HOME/.loker/logs/launchd-$1.log</string>
</dict>
</plist>
EOF
}

at() {
    printf '<dict><key>Hour</key><integer>%s</integer><key>Minute</key><integer>%s</integer></dict>' "$1" "$2"
}

plist daily "$(at 4 0)" >"$agents/$label-daily.plist"
fast="<array>"
for hour in 1 7 10 13 16 19 22; do
    fast="$fast$(at "$hour" 15)"
done
plist fast "$fast</array>" >"$agents/$label-fast.plist"

for job in daily fast; do
    plutil -lint -s "$agents/$label-$job.plist"
    launchctl bootout "gui/$(id -u)/$label-$job" 2>/dev/null || true
    launchctl bootstrap "gui/$(id -u)" "$agents/$label-$job.plist"
done
echo "installed $label-daily (04:00) and $label-fast (01:15, then every 3 hours from 07:15 to 22:15)"
echo "logs: ~/.loker/logs; stop: $bin/loker-refresh.sh stop"
