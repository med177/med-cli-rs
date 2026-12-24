#!/bin/sh
TARGET="${1:-.}"
echo "Disk Kullanımı (df -h) — $TARGET"
echo ""
df -h "$TARGET"
