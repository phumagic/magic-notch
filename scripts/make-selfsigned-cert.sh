#!/usr/bin/env bash
# Create a long-lived self-signed code-signing certificate for release builds.
# A STABLE certificate keeps the app's designated requirement constant, so macOS remembers
# granted permissions (Calendar, Automation...) across updates. LOSE IT = users get re-prompted.
#
# Output: ./magic-notch-selfsign.p12 (+ prints the base64 for the GitHub secret).
# Back the .p12 up offline in two places. NEVER commit it.
set -euo pipefail
NAME="Magic Notch Self-Signed"
PASS="${1:-$(openssl rand -base64 18)}"
DIR="$(mktemp -d)"; trap 'rm -rf "$DIR"' EXIT

cat > "$DIR/openssl.cnf" <<CNF
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = $NAME
[ext]
basicConstraints = critical,CA:false
keyUsage = critical,digitalSignature
extendedKeyUsage = critical,codeSigning
CNF

openssl req -x509 -newkey rsa:2048 -nodes -days 3650 -keyout "$DIR/key.pem" -out "$DIR/cert.pem" -config "$DIR/openssl.cnf"
openssl pkcs12 -export -inkey "$DIR/key.pem" -in "$DIR/cert.pem" -name "$NAME" -out magic-notch-selfsign.p12 -passout "pass:$PASS" -keypbe PBE-SHA1-3DES -certpbe PBE-SHA1-3DES -macalg sha1

echo "Created magic-notch-selfsign.p12"
echo "SELF_SIGN_CERT_PASSWORD = $PASS"
echo "SELF_SIGN_CERT_P12 (base64) -> run: base64 -i magic-notch-selfsign.p12 | pbcopy"
