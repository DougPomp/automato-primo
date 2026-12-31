import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(__dirname, 'dist');
const artifactsRoot = path.resolve(__dirname, 'artefatos');
const types = {
  '.html': 'text/html; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.webp': 'image/webp',
  '.pdf': 'application/pdf',
  '.m4a': 'audio/mp4',
  '.mp3': 'audio/mpeg',
  '.mp4': 'video/mp4',
  '.json': 'application/json; charset=utf-8',
  '.webmanifest': 'application/manifest+json; charset=utf-8',
  '.xml': 'application/xml; charset=utf-8',
  '.txt': 'text/plain; charset=utf-8',
  '.wasm': 'application/wasm',
};

const baseHeaders = {
  'Cache-Control': 'no-store',
  'X-Content-Type-Options': 'nosniff',
  'Referrer-Policy': 'no-referrer',
};

function sendText(res, code, msg) {
  res.writeHead(code, { 'Content-Type': 'text/plain; charset=utf-8', ...baseHeaders });
  res.end(msg);
}

const server = http.createServer((req, res) => {
  let urlPath;
  try {
    urlPath = decodeURIComponent((req.url || '/').split('?')[0]);
  } catch {
    sendText(res, 400, 'Bad request');
    return;
  }
  let file;
  let allowedRoot = root;
  if (urlPath === '/Apresentacao_Automato_Primo.pdf') {
    allowedRoot = __dirname;
    file = path.resolve(__dirname, 'Apresentacao_Automato_Primo.pdf');
  } else if (urlPath === '/Apresentacao_Foco_Automato_Primo.pdf') {
    allowedRoot = __dirname;
    file = path.resolve(__dirname, 'Apresentacao_Foco_Automato_Primo.pdf');
  } else if (urlPath === '/Automato_Primo_PT.pdf') {
    allowedRoot = path.resolve(__dirname, 'paper', 'pt-BR');
    file = path.resolve(allowedRoot, 'Automato_Primo_PT.pdf');
  } else if (urlPath === '/Automato_Primo_EN.pdf') {
    allowedRoot = path.resolve(__dirname, 'paper', 'en');
    file = path.resolve(allowedRoot, 'Automato_Primo_EN.pdf');
  } else if (urlPath === '/apresentacao.html') {
    allowedRoot = artifactsRoot;
    file = path.resolve(artifactsRoot, 'apresentacao_automato_primo.html');
  } else if (urlPath === '/apresentacao-automato.html') {
    allowedRoot = artifactsRoot;
    file = path.resolve(artifactsRoot, 'apresentacao_foco_automato_primo.html');
  } else if (urlPath.startsWith('/capturas_interface/')) {
    allowedRoot = path.resolve(artifactsRoot, 'capturas_interface');
    file = path.resolve(artifactsRoot, urlPath.slice(1));
  } else {
    const rel = urlPath === '/' ? 'index.html' : urlPath.replace(/^\/+/, '');
    file = path.resolve(root, rel);
  }
  const relToRoot = path.relative(allowedRoot, file);
  if (relToRoot.startsWith('..') || path.isAbsolute(relToRoot)) {
    sendText(res, 403, 'Forbidden');
    return;
  }
  fs.stat(file, (err, stat) => {
    if (err || !stat.isFile()) {
      sendText(res, 404, 'Not found');
      return;
    }
    const contentType = types[path.extname(file)] || 'application/octet-stream';
    const total = stat.size;
    const range = req.headers.range;
    if (range) {
      const m = /^bytes=(\d*)-(\d*)$/.exec(String(range).trim());
      if (!m || (m[1] === '' && m[2] === '')) {
        res.writeHead(416, { 'Content-Range': `bytes */${total}`, ...baseHeaders });
        res.end();
        return;
      }
      let start;
      let end;
      if (m[1] === '') {
        const suffix = Number.parseInt(m[2], 10);
        start = Math.max(0, total - suffix);
        end = total - 1;
      } else {
        start = Number.parseInt(m[1], 10);
        end = m[2] === '' ? total - 1 : Math.min(Number.parseInt(m[2], 10), total - 1);
      }
      if (!Number.isFinite(start) || !Number.isFinite(end) || start < 0 || start >= total || start > end) {
        res.writeHead(416, { 'Content-Range': `bytes */${total}`, ...baseHeaders });
        res.end();
        return;
      }
      res.writeHead(206, {
        'Content-Type': contentType,
        'Accept-Ranges': 'bytes',
        'Content-Range': `bytes ${start}-${end}/${total}`,
        'Content-Length': end - start + 1,
        ...baseHeaders,
      });
      if (req.method === 'HEAD') { res.end(); return; }
      fs.createReadStream(file, { start, end }).pipe(res);
      return;
    }
    res.writeHead(200, {
      'Content-Type': contentType,
      'Accept-Ranges': 'bytes',
      'Content-Length': total,
      ...baseHeaders,
    });
    if (req.method === 'HEAD') { res.end(); return; }
    fs.createReadStream(file).pipe(res);
  });
});

server.on('error', err => {
  if (err.code === 'EADDRINUSE') {
    server.listen(0, '127.0.0.1', () => console.log(`Servidor ativo em http://127.0.0.1:${server.address().port}`));
  } else {
    throw err;
  }
});

server.listen(4173, '127.0.0.1', () => console.log(`Servidor ativo em http://127.0.0.1:${server.address().port}`));
