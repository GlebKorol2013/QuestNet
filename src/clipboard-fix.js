// Make "Copy" buttons on websites (code blocks in Google AI, GitHub, etc.) work inside the child WebView.
// navigator.clipboard may reject when the page is not focused or the call is made from a frame without permission;
// fall back to the classic execCommand('copy') in that case.
(() => {
  try {
    const clip = navigator.clipboard;
    if (!clip || clip.__questnetFix) return;
    const legacyCopy = text => {
      const area = document.createElement('textarea');
      area.value = String(text);
      area.setAttribute('readonly', '');
      area.style.cssText = 'position:fixed;top:0;left:0;width:1px;height:1px;opacity:0;pointer-events:none';
      const root = document.body || document.documentElement;
      const selection = document.getSelection();
      const saved = selection && selection.rangeCount ? selection.getRangeAt(0) : null;
      root.appendChild(area);
      area.focus({ preventScroll: true });
      area.select();
      let ok = false;
      try { ok = document.execCommand('copy'); } catch (_) {}
      area.remove();
      if (saved && selection) { selection.removeAllRanges(); selection.addRange(saved); }
      return ok;
    };
    const writeText = clip.writeText && clip.writeText.bind(clip);
    const write = clip.write && clip.write.bind(clip);
    Object.defineProperty(clip, '__questnetFix', { value: true });
    clip.writeText = async text => {
      try { if (writeText) return await writeText(text); } catch (error) { if (legacyCopy(text)) return; throw error; }
      if (!legacyCopy(text)) throw new DOMException('Copy failed', 'NotAllowedError');
    };
    clip.write = async items => {
      try { if (write) return await write(items); } catch (error) {
        try {
          for (const item of items || []) {
            if (item.types && item.types.includes('text/plain')) {
              const blob = await item.getType('text/plain');
              if (legacyCopy(await blob.text())) return;
            }
          }
        } catch (_) {}
        throw error;
      }
    };
  } catch (_) {}
})();
