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
  '.pdf': 'application/pdf',
  '.json': 'application/json; charset=utf-8',
  '.wasm': 'application/wasm',
};

const server = http.createServer((req, res) => {
  const urlPath = decodeURIComponent((req.url || '/').split('?')[0]);
  let file;
  let allowedRoot = root;
  if (urlPath === '/Apresentacao_Automato_Primo.pdf') {
    allowedRoot = __dirname;
    file = path.resolve(__dirname, 'Apresentacao_Automato_Primo.pdf');
  } else if (urlPath === '/Apresentacao_Foco_Automato_Primo.pdf') {
    allowedRoot = __dirname;
    file = path.resolve(__dirname, 'Apresentacao_Foco_Automato_Primo.pdf');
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
  if (!file.startsWith(allowedRoot)) {
    res.writeHead(403);
    res.end();
    return;
  }
  fs.readFile(file, (err, data) => {
    if (err) {
      res.writeHead(404);
      res.end('Not found');
      return;
    }
    res.writeHead(200, {
      'Content-Type': types[path.extname(file)] || 'application/octet-stream',
      'Cache-Control': 'no-store',
    });
    res.end(data);
  });
});

server.on('error', err => {
  if (err.code === 'EADDRINUSE') {
    server.listen(0, () => console.log(`Servidor ativo em http://localhost:${server.address().port}`));
  } else {
    throw err;
  }
});

server.listen(4173, () => console.log(`Servidor ativo em http://localhost:${server.address().port}`));
