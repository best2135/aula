#!/bin/sh
# Re-download the official AULA F75 Windows configurators, verify SHA-256,
# and unpack them with innoextract. Never executes any OEM code.
#
# Usage: tools/fetch-oem.sh <work-dir>
#   <work-dir> receives downloads/, unpacked/current/, unpacked/epomaker-v2/
#   and unpacked/wired-1.0.3.4/. Defaults to ./oem-work.
set -eu

WORK=${1:-./oem-work}
DL="$WORK/downloads"
mkdir -p "$DL" "$WORK/unpacked/current" "$WORK/unpacked/epomaker-v2" \
	"$WORK/unpacked/wired-1.0.3.4"

command -v innoextract >/dev/null || { echo "innoextract not found" >&2; exit 1; }
command -v curl >/dev/null || { echo "curl not found" >&2; exit 1; }

# name|url|sha256 -- the field= tokens are the ones aulastar.com served in
# Dec 2026; if a download 403s, refresh them from the drive listing pages
# https://www.aulastar.com/drive (F75, aid 548),
# https://www.aulastar.com/drive/list_28_8/ (F75 Wired Version, aid 772).
fetch() {
	name=$1 url=$2 sum=$3
	if [ -f "$DL/$name" ] && \
		[ "$(sha256sum "$DL/$name" | cut -d' ' -f1)" = "$sum" ]; then
		echo "cached: $name"
		return
	fi
	echo "download: $name"
	curl -L --fail -o "$DL/$name" "$url"
	got=$(sha256sum "$DL/$name" | cut -d' ' -f1)
	[ "$got" = "$sum" ] || { echo "SHA-256 mismatch for $name: $got" >&2; exit 1; }
	echo "verified: $name"
}

URL_CURRENT='https://www.aulastar.com/index.php?m=home&c=View&a=custom_download_file&aid=548&lang=&field=412bAVICAgAFAFFTCQQJDwpXUVFaAQRVAAEAV1RQEVgXURc'
URL_WIRED='https://www.aulastar.com/index.php?m=home&c=View&a=custom_download_file&aid=772&lang=&field=117cCQEIVQcJU1MEBgcKV1pUBQMEAlUHAlMDUVRRRAtDVUY'
URL_EPOMAKER_ZIP='https://orders.epomaker.com/software/AULA_F75_Setup_v2.zip'

fetch 'AULA F75 driver.exe' "$URL_CURRENT" \
	f9938e1e365114101f5963ef7826fbb554ab8fcc4ea4ce792a96458c456ad886
fetch 'AULA F75 Wired Version driver.exe' "$URL_WIRED" \
	ad4078295aa2f4800cbfb8d2ec4ebec0f325b0d3f1170301d25f58b94e089f03
fetch 'AULA_F75_Setup_v2.zip' "$URL_EPOMAKER_ZIP" \
	3c429185215f60e668a96f06693ab1c4e4aa471ee575a8c3d34e3861c9dc97f2

# Older Epomaker-distributed build: zip contains one inner Inno installer.
if [ ! -f "$DL/AULA F75 Setup v2.0 20240509.exe" ]; then
	python3 -I - "$DL/AULA_F75_Setup_v2.zip" "$DL" <<'PY'
import pathlib, sys, zipfile
src, dst = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
with zipfile.ZipFile(src) as z:
    for name in z.namelist():
        (dst / pathlib.Path(name).name).write_bytes(z.read(name))
PY
fi

# Static unpack only. innoextract reads the installer; nothing is run.
innoextract --output-dir "$WORK/unpacked/current" \
	"$DL/AULA F75 driver.exe"
innoextract --output-dir "$WORK/unpacked/epomaker-v2" \
	"$DL/AULA F75 Setup v2.0 20240509.exe"
innoextract --output-dir "$WORK/unpacked/wired-1.0.3.4" \
	"$DL/AULA F75 Wired Version driver.exe"

echo "done: $WORK/downloads, $WORK/unpacked/{current,epomaker-v2,wired-1.0.3.4}"
