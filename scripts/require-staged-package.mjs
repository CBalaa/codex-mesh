// A source-tree npm pack would omit the binary. The release builder invokes npm
// pack from an allowlisted stage without source lifecycle scripts.
import fs from 'node:fs';
if (!fs.existsSync(new URL('../release.json', import.meta.url))) {
  console.error('Source checkout is not a distributable npm package. Run npm run pack:release after cargo build --release --locked; it stages binaries/Skill and runs npm pack.');
  process.exit(1);
}
