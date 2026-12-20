#!/bin/sh
# Refresh the loker store from launchd, one ingest at a time.
#
#   loker-refresh.sh daily   every configured source and discovered board;
#                            waits up to an hour for a running ingest
#   loker-refresh.sh fast    only the sources config.toml lists; skipped
#                            when another ingest is running
#   loker-refresh.sh stop    unload both launchd agents and remove them
#
# Logs go to ~/.loker/logs/<mode>.log, rotated at 5 MB (one old copy kept).
set -u

mode=${1:?usage: loker-refresh.sh daily|fast|stop}
label=local.loker.ingest

if [ "$mode" = stop ]; then
    for job in daily fast; do
        launchctl bootout "gui/$(id -u)/$label-$job" 2>/dev/null
        rm -f "$HOME/Library/LaunchAgents/$label-$job.plist"
    done
    echo "stopped: $label-daily and $label-fast are unloaded and removed"
    exit 0
fi

case "$mode" in
    daily) wait=3600 ;;
    fast) wait=0 ;;
    *)
        echo "usage: loker-refresh.sh daily|fast|stop" >&2
        exit 2
        ;;
esac

unset LOKER_HOME
store="$HOME/.loker"
logs="$store/logs"
log="$logs/$mode.log"
mkdir -p "$logs"
if [ -f "$log" ] && [ "$(stat -f %z "$log")" -gt 5242880 ]; then
    mv -f "$log" "$log.1"
fi

{
    echo "=== $(date '+%Y-%m-%dT%H:%M:%S%z') $mode start"
    if [ "$mode" = daily ]; then
        lockf -s -t "$wait" "$store/ingest.lock" loker ingest --all
    else
        lockf -s -t "$wait" "$store/ingest.lock" loker ingest --all --no-discovered
    fi
    status=$?
    # lockf exits 75 (EX_TEMPFAIL) when the lock stays taken.
    if [ "$status" -eq 75 ]; then
        echo "skipped: another ingest is running"
    fi
    echo "=== $(date '+%Y-%m-%dT%H:%M:%S%z') $mode exit $status"
} >>"$log" 2>&1
