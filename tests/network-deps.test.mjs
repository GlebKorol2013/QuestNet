import { strict as assert } from 'node:assert';
import { readFile } from 'node:fs/promises';
const read=path=>readFile(new URL('../'+path,import.meta.url),'utf8');
const [app,ai,net,store,crx,bat]=await Promise.all(['src-tauri/Cargo.toml','components/questai-core/Cargo.toml','components/questnet-http/src/lib.rs','src-tauri/src/store_install.rs','src-tauri/src/store_crx.rs','BUILD EXE.bat'].map(read));
assert.doesNotMatch(app,/^reqwest\s*=/m);assert.doesNotMatch(ai,/^reqwest\s*=/m);
assert.match(app,/crx3\s*=\s*\{\s*path/);assert.match(store,/questnet_http::store_get/);assert.match(crx,/crx3::verify/);
assert.match(net,/System32/);assert.match(net,/Stdio::piped/);assert.match(net,/--config/);assert.doesNotMatch(net,/"--location"|"-L"/);
assert.doesNotMatch(bat,/nasm\s+-version/i);console.log('Windows network dependency contracts: curl, CRX verification and no direct reqwest/NASM requirement (static)');
