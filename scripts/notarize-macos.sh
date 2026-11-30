#!/bin/bash
# Notarizes a zipped macOS app with Apple's notary service, staples the
# ticket to the app and zips it again. Usage:
#   scripts/notarize-macos.sh ZIP APP
# Needs APPLE_ID, APPLE_APP_PASSWORD and APPLE_TEAM_ID. The runner can lose
# its network for a moment, so each step retries.
set -euo pipefail
zip=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
app=$2
auth=(--apple-id "$APPLE_ID" --password "$APPLE_APP_PASSWORD" --team-id "$APPLE_TEAM_ID")
id=
for attempt in 1 2 3; do
  if out=$(xcrun notarytool submit "$zip" "${auth[@]}" --output-format json); then
    id=$(python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])' <<<"$out") && break
  fi
  echo "::warning::Upload to the notary service failed (attempt $attempt)"
  sleep 30
done
[ -n "$id" ] || { echo "::error::Couldn't upload to the notary service"; exit 1; }
echo "Submission $id"
status=
for attempt in 1 2 3 4 5 6; do
  xcrun notarytool wait "$id" "${auth[@]}" --timeout 45m || true
  if out=$(xcrun notarytool info "$id" "${auth[@]}" --output-format json); then
    status=$(python3 -c 'import json,sys; print(json.load(sys.stdin)["status"])' <<<"$out" || true)
    [ "$status" != "In Progress" ] && break
  fi
  echo "::warning::Lost track of notarization $id (attempt $attempt), checking again"
  sleep 30
done
if [ "$status" != Accepted ]; then
  echo "::error::Notarization $id: ${status:-no answer}"
  xcrun notarytool log "$id" "${auth[@]}" || true
  exit 1
fi
for attempt in 1 2 3 4 5; do
  xcrun stapler staple "$app" && break
  [ "$attempt" = 5 ] && exit 1
  sleep 30
done
rm "$zip"
(cd "$(dirname "$app")" && ditto -c -k --keepParent "$(basename "$app")" "$zip")
