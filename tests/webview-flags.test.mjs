import { strict as assert } from 'node:assert';
import { readFile } from 'node:fs/promises';
const main=await readFile(new URL('../src-tauri/src/main.rs',import.meta.url),'utf8');
assert.match(main,/var\("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"\)/);
assert.match(main,/--silent-debugger-extension-api --disable-notifications --disable-background-networking/);
assert.match(main,/fn main\(\)\s*\{\s*configure_webview2_arguments\(\);\s*tauri::Builder/);
assert.doesNotMatch(main,/--load-extension=/);
console.log('WebView2 flags: before startup, preserve existing args, no unconsented folder loading (static)');
