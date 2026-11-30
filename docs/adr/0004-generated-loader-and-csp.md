# 0004 – The generated loader and the content-security policy

The only HTML is the loader written by `scripts/build_wasm.sh` from a template inside the script, plus a generated `loader-<hash>.js` and
`loader-<hash>.css`. CSP: `script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; style-src-attr 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'`.
`style-src-attr 'unsafe-inline'` is needed only because Iced sets the canvas size with a `style` attribute. There is no inline script and no remote host.
