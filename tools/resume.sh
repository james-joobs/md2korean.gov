#!/bin/sh
# Run on the online collection workstation, one foreground job at a time.
# A source can also be resumed by itself, e.g. sh tools/resume.sh forms.
set -eu
cd "$(dirname "$0")/.."
case "${1:-all}" in
  forms) python3 tools/forms.py --pages "${PAGES:-10}" --all-types --limit "${FILES:-300}" ;;
  mois|moel|mof|fsc) python3 tools/boards.py "$1" --refresh --spread --pages "${PAGES:-320}" --details 20 ;;
  korea) python3 tools/harvest.py korea --limit "${PAGES:-60}" ;;
  mss|mcst|biz) python3 tools/harvest.py "$1" --limit "${FILES:-300}" ;;
  all) for job in forms korea moel mois fsc mof mcst mss biz; do sh tools/resume.sh "$job"; done ;;
  *) echo "forms | korea | moel | mois | fsc | mof | mcst | mss | biz | all" >&2; exit 1 ;;
esac
