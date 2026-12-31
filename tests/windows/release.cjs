// Stands in for GitHub's release page: one version, far ahead, whose file is the one given.
const http = require('http'), fs = require('fs'), crypto = require('crypto'), path = require('path');
const [file, name = path.basename(process.argv[2]), host = '127.0.0.1'] = process.argv.slice(2), body = fs.readFileSync(file), base = `http://${host}:8123`;
const list = JSON.stringify([{ tag_name: 'v99.0.0', draft: false, assets: [{ name, state: 'uploaded', size: body.length, digest: 'sha256:' + crypto.createHash('sha256').update(body).digest('hex'), browser_download_url: `${base}/${name}` }] }]);
http.createServer((q, r) => { console.log(q.url); r.end(q.url === '/list.json' ? list : body); }).listen(8123, '0.0.0.0');
