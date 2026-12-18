#!/bin/sh
# Stormo Pi entrypoint wrapper: applies the per-agent Landlock/seccomp sandbox
# (see stormo-sandbox) before exec'ing the real Pi binary.
if [ "${STORMO_SANDBOX:-1}" = "0" ]; then
  exec /usr/local/bin/pi-real "$@"
fi
exec /usr/local/bin/stormo-sandbox /usr/local/bin/pi-real "$@"
