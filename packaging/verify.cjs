// Проверка локальных артефактов релиза до публикации. Node.js, без сторонних пакетов.
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const crypto = require('node:crypto');

const read = file => fs.readFileSync(path.resolve(__dirname, '../target/dist', file));
const grass = file => fs.readFileSync(path.resolve(__dirname, '../assets/wavy_grass_clock_v2', file));
const wallpaper = JSON.parse(grass('project.json'));
assert.equal(wallpaper.type, 'web');
assert.equal(wallpaper.general.properties.light.value, true);
const html = grass(wallpaper.file).toString();
for (const file of ['field.js', 'field.webm', 'google-sans-clock.woff2', 'google-sans-date.woff2']) {
    assert(html.includes(file) && grass(file).length > 0, 'Missing wallpaper resource ' + file);
}
assert(grass(wallpaper.preview).length > 0);
assert.equal(crypto.createHash('sha256').update(grass('field.webm')).digest('hex'),
    '0c6bb2e5287577997f99b13ac23cd7dcb0dd263cf3700196135b9235c093161c');
const key = fs.readFileSync(path.join(__dirname, 'vela.pub'), 'utf8').trim();
const pub = crypto.createPublicKey({ format: 'der', type: 'spki', key: Buffer.from('302a300506032b6570032100' + key, 'hex') });
const data = read('manifest.txt');
const sig = Buffer.from(read('manifest.sig').toString().trim(), 'hex');
assert(crypto.verify(null, data, pub, sig), 'Invalid release signature');
const hash = crypto.createHash('sha256').update(read('VelaShell-Setup.exe')).digest('hex');
const version = fs.readFileSync(path.join(__dirname, '../vendor/smooth/Cargo.toml'), 'utf8').match(/^version = "(\d+\.\d+\.\d+)"$/m)[1];
assert.deepEqual(data.toString().trimEnd().split(/\r?\n/), [
    'winrust-manifest 1', 'version v' + version, hash + ' VelaShell-Setup.exe'
]);
console.log('Verified Vela Shell ' + version + ' SHA-256 ' + hash);
