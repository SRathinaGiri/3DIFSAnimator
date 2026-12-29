# Copies the finished programs and the example recipes into the plugin.
# Run after: cargo build --release
$root = Split-Path $PSScriptRoot
$skill = Join-Path $root 'plugin/skills/3d-ifs'
New-Item -ItemType Directory -Force "$skill/bin", "$skill/examples" | Out-Null
Copy-Item "$root/target/release/ifs-render.exe" "$skill/bin" -Force
Copy-Item "$root/recipes/*.json" "$skill/examples" -Force
Copy-Item "$root/LICENSE" "$skill/LICENSE.txt" -Force
Copy-Item "$root/THIRD-PARTY.md" $skill -Force
Copy-Item "$root/LICENSE" "$root/plugin/LICENSE" -Force
