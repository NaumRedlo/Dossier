#!/usr/bin/env bash
# Only the publish step has the signing secret. Never expose it to build jobs.
set -euo pipefail
umask 077
manifest=${1:?expected a checksum manifest}
public=${DOSSIER_UPDATE_PUBLIC_KEY_HEX-}
private=${DOSSIER_UPDATE_SIGNING_KEY-}
unset DOSSIER_UPDATE_SIGNING_KEY
[[ -s "$manifest" && ! -e "$manifest.sig" ]]
if [[ -z "$public" && -z "$private" ]]; then
    echo "Update signing is not configured."
    exit 0
fi
if [[ ! "$public" =~ ^[a-fA-F0-9]{64}$ || -z "$private" ]]; then
    echo 'Update signing requires both the public key and the signing secret.' >&2
    exit 1
fi
dir=$(mktemp -d)
trap 'rm -rf -- "$dir"' EXIT
printf '%s\n' "$private" > "$dir/key.pem"
unset private
openssl pkey -in "$dir/key.pem" -passin pass: -pubout -out "$dir/public.pem"
actual=$(openssl pkey -pubin -in "$dir/public.pem" -outform DER | tail -c 32 | od -An -v -tx1 | tr -d '[:space:]')
if [[ "$actual" != "$(printf '%s' "$public" | tr '[:upper:]' '[:lower:]')" ]]; then
    echo 'Signing key does not match the key embedded in the app.' >&2
    exit 1
fi
openssl pkeyutl -sign -rawin -inkey "$dir/key.pem" -passin pass: -in "$manifest" -out "$dir/signature"
[[ $(wc -c < "$dir/signature") -eq 64 ]]
openssl pkeyutl -verify -rawin -pubin -inkey "$dir/public.pem" -in "$manifest" -sigfile "$dir/signature"
mv "$dir/signature" "$manifest.sig"
