#!/usr/bin/env sh
set -eu

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DIST_DIR="$REPO_ROOT/dist"
APT_DIR="$DIST_DIR/apt-repo"
ARCH="${APT_ARCH:-$(dpkg --print-architecture)}"
KEY_ID="${GPG_KEY_ID:-}"

if [ -z "$KEY_ID" ]; then
    echo "Set GPG_KEY_ID to your GPG key ID or email (see: gpg --list-secret-keys)." >&2
    exit 1
fi

set -- "$DIST_DIR"/*.deb
if [ ! -f "$1" ]; then
    echo "No .deb packages found in $DIST_DIR. Run ./scripts/build-deb.sh first." >&2
    exit 1
fi

BIN_REL="dists/stable/main/binary-${ARCH}"
rm -rf "$APT_DIR"
mkdir -p "$APT_DIR/pool/main" "$APT_DIR/$BIN_REL"

for deb in "$DIST_DIR"/*.deb; do
    cp -f "$deb" "$APT_DIR/pool/main/"
done

(
    cd "$APT_DIR"
    dpkg-scanpackages --arch "$ARCH" pool/main > "$BIN_REL/Packages"
    gzip -9c "$BIN_REL/Packages" > "$BIN_REL/Packages.gz"

    apt-ftparchive \
        -o "APT::FTPArchive::Release::Origin=Personal OS" \
        -o "APT::FTPArchive::Release::Label=Personal OS" \
        -o "APT::FTPArchive::Release::Suite=stable" \
        -o "APT::FTPArchive::Release::Codename=stable" \
        -o "APT::FTPArchive::Release::Architectures=$ARCH" \
        -o "APT::FTPArchive::Release::Components=main" \
        release dists/stable > dists/stable/Release

    gpg --batch --yes --default-key "$KEY_ID" --armor --detach-sign \
        -o dists/stable/Release.gpg dists/stable/Release
    gpg --batch --yes --default-key "$KEY_ID" --clearsign \
        -o dists/stable/InRelease dists/stable/Release
    gpg --batch --yes --export "$KEY_ID" > personal-os.gpg
    : > .nojekyll
    cat > index.html <<'HTML'
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Personal OS — APT Repository</title>
<link rel="preconnect" href="https://fonts.googleapis.com">
<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
<link href="https://fonts.googleapis.com/css2?family=Atkinson+Hyperlegible:wght@400;700&family=Pixelify+Sans:wght@600;700&display=swap" rel="stylesheet">
<style>
  :root {
    --paper: #f4efe2;
    --sidebar: #e7dfca;
    --surface: #ffffff;
    --ink: #141414;
    --muted: #4a4a4a;
    --accent: #6b91ff;
    --outer: #3f8f8a;
    --yellow: #ffd23f;
    --mint: #8fe3b0;
    --sky: #a9c8ff;
    --pink: #ffb4d0;
  }
  * { box-sizing: border-box; border-radius: 0 !important; }
  body {
    margin: 0;
    min-height: 100vh;
    background: var(--paper);
    color: var(--ink);
    font-family: "Atkinson Hyperlegible", system-ui, -apple-system, sans-serif;
    border: 3px solid var(--outer);
    line-height: 1.5;
  }
  header {
    background: var(--accent);
    color: var(--ink);
    border-bottom: 3px solid var(--ink);
    padding: 14px 24px;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
  }
  h1, h2, .pixel {
    font-family: "Pixelify Sans", monospace;
    margin: 0;
    letter-spacing: 0.01em;
  }
  main { max-width: 880px; margin: 32px auto; padding: 0 20px 48px; }
  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(160px, 1fr));
    gap: 12px;
    margin-bottom: 24px;
  }
  .tile {
    border: 3px solid var(--ink);
    box-shadow: 4px 4px 0 var(--ink);
    padding: 12px 14px;
  }
  .tile.yellow { background: var(--yellow); }
  .tile.mint { background: var(--mint); }
  .tile.sky { background: var(--sky); }
  .tile.pink { background: var(--pink); }
  .tile small { display: block; font-weight: 700; font-size: 12px; }
  .tile strong { font-family: "Pixelify Sans", monospace; font-size: 20px; }
  .panel {
    background: var(--surface);
    border: 3px solid var(--ink);
    box-shadow: 4px 4px 0 var(--ink);
    padding: 20px;
    margin-bottom: 20px;
  }
  pre {
    background: var(--sidebar);
    border: 3px solid var(--ink);
    padding: 14px;
    overflow-x: auto;
    font-family: "Atkinson Hyperlegible", monospace;
    font-size: 14px;
    margin: 12px 0;
  }
  .actions { display: flex; flex-wrap: wrap; gap: 12px; margin-top: 12px; }
  .btn {
    display: inline-block;
    padding: 8px 16px;
    border: 3px solid var(--ink);
    box-shadow: 4px 4px 0 var(--ink);
    background: var(--surface);
    color: var(--ink);
    text-decoration: none;
    font-weight: 700;
    font-family: inherit;
    font-size: 14px;
    cursor: pointer;
  }
  .btn.primary { background: var(--accent); }
  .btn:active { transform: translate(3px, 3px); box-shadow: 1px 1px 0 var(--ink); }
  .muted { color: var(--muted); font-size: 14px; }
</style>
</head>
<body>
<header>
  <h1>PERSONAL OS — APT REPO</h1>
  <span class="pixel">DEBIAN / UBUNTU</span>
</header>
<main>
  <div class="tiles">
    <div class="tile yellow"><small>PACKAGE</small><strong>personal-os</strong></div>
    <div class="tile mint"><small>SUITE</small><strong>stable / main</strong></div>
    <div class="tile sky"><small>SIGNING</small><strong>GPG InRelease</strong></div>
    <div class="tile pink"><small>USER DATA</small><strong>~/.personal_os</strong></div>
  </div>
  <section class="panel">
    <h2>Install &amp; Receive Automatic Updates</h2>
    <p class="muted">Run these commands once on Debian, Ubuntu, or Pop!_OS. Future updates arrive automatically via <code>sudo apt update &amp;&amp; sudo apt upgrade</code>.</p>
    <pre id="cmd">curl -fsSL https://okeayomidepeter.github.io/PersonalOs/personal-os.gpg | sudo tee /etc/apt/keyrings/personal-os.gpg &gt;/dev/null
echo "deb [signed-by=/etc/apt/keyrings/personal-os.gpg] https://okeayomidepeter.github.io/PersonalOs stable main" | sudo tee /etc/apt/sources.list.d/personal-os.list
sudo apt update &amp;&amp; sudo apt install personal-os</pre>
    <div class="actions">
      <button class="btn primary" onclick="navigator.clipboard.writeText(document.getElementById('cmd').innerText)">Copy commands</button>
      <a class="btn" href="https://okeayomidepeter.github.io/PersonalOs/personal-os.gpg">Download GPG key</a>
      <a class="btn" href="https://github.com/OkeAyomidePeter/PersonalOs">View source on GitHub</a>
    </div>
  </section>
</main>
</body>
</html>
HTML
)

echo "Built signed APT repository in: $APT_DIR"
