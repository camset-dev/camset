#!/bin/sh
# Installs Camset Editor for the current user (no root): the program and its camera definitions together in
# ~/.local/share/camset-editor, linked from ~/.local/bin, and its menu entry and icon under ~/.local/share.
# Run from the unpacked folder:   sh install.sh
# The editor finds its definitions beside the program (the link is followed). Installing again replaces them and
# leaves your own, in ~/.config/camset_editor/definitions, as they are.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
share="$HOME/.local/share/camset-editor"
mkdir -p "$HOME/.local/bin" "$share" "$HOME/.local/share/applications" "$HOME/.local/share/icons/hicolor/512x512/apps"
install -m 755 "$here/camset_editor" "$share/camset_editor"
rm -rf "$share/definitions"
cp -R "$here/definitions" "$share/definitions"
find "$share/definitions" -name '.DS_Store' -delete
chmod -R u+rwX,go+rX "$share/definitions"
# the licences beside the program too: Settings > About > Third-party licences opens the page from there
for f in LICENSE THIRD_PARTY_LICENSES.html; do
  if [ -f "$here/$f" ]; then install -m 644 "$here/$f" "$share/$f"; fi
done
ln -sf "$share/camset_editor" "$HOME/.local/bin/camset_editor"
install -m 644 "$here/camset-editor.png" "$HOME/.local/share/icons/hicolor/512x512/apps/camset-editor.png"
# the program's full path, quoted and escaped per the Desktop Entry specification
CAMSET_BIN="$HOME/.local/bin/camset_editor" awk '{
  if (index($0, "Exec=camset_editor") == 1) {
    sub(/^Exec=camset_editor/, "")
    p = ENVIRON["CAMSET_BIN"]
    gsub(/\\/, "\\\\", p)
    gsub(/"/, "\\\"", p)
    gsub(/\$/, "\\$", p)
    gsub(/`/, "\\`", p)
    printf "Exec=\"%s\"%s\n", p, $0
  } else {
    print
  }
}' "$here/camset-editor.desktop" > "$HOME/.local/share/applications/camset-editor.desktop"
echo "Installed. Camset Editor is in your applications menu."
