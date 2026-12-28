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
  '.json': 'application/json; charset=utf-8',
  '.wasm': 'application/wasm',
};

const server = http.createServer((req, res) => {
  let urlPath;
  try {
    urlPath = decodeURIComponent((req.url || '/').split('?')[0]);
  } catch {
    res.writeHead(400, {
      'Content-Type': 'text/plain; charset=utf-8',
      'X-Content-Type-Options': 'nosniff',
      'Referrer-Policy': 'no-referrer',
    });
    res.end('Bad request');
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
    res.writeHead(403, {
      'Content-Type': 'text/plain; charset=utf-8',
      'X-Content-Type-Options': 'nosniff',
      'Referrer-Policy': 'no-referrer',
    });
    res.end('Forbidden');
    return;
  }
  fs.readFile(file, (err, data) => {
    if (err) {
      res.writeHead(404, {
        'Content-Type': 'text/plain; charset=utf-8',
        'X-Content-Type-Options': 'nosniff',
        'Referrer-Policy': 'no-referrer',
      });
      res.end('Not found');
      return;
    }
    res.writeHead(200, {
      'Content-Type': types[path.extname(file)] || 'application/octet-stream',
      'Cache-Control': 'no-store',
      'X-Content-Type-Options': 'nosniff',
      'Referrer-Policy': 'no-referrer',
    });
    res.end(data);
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
