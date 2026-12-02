#!/usr/bin/env bash
# Builds opendj.app into dist/: the landing pages as they are, plus the
# Starlight docs (docs/) in dist/docs and the Gear page's data in dist/gear. Cloudflare Pages runs this with the
# project's root directory set to website/ and the output directory set to
# dist; its build image has Node (version in .node-version).
set -euo pipefail
cd "$(dirname "$0")"

rm -rf dist
mkdir -p dist
cp -R index.html 404.html favicon.ico style.css home.css main.js _headers assets tutorials about releases privacy stats gear dist/

cd docs
npm ci --no-audit --no-fund
npm run build
cd ..
# The Gear page's data, from the controller list and the docs' drawings.
python3 tools/gear.py .. dist
echo "Built $(find dist -type f | wc -l) files into website/dist"
