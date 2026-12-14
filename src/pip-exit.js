(async () => {
  const key = '__questnetMiniPlayerV1', state = window[key];
  if (!state) return 'none';
  try {
    state.host?.remove();
    state.hideScrollbars?.remove();
    for (const [el,name,fn,capture] of (state.listeners || [])) el.removeEventListener(name,fn,capture);
    for (const [element, prop, value, priority] of state.changes.reverse()) {
      if (value) element.style.setProperty(prop,value,priority); else element.style.removeProperty(prop);
    }
    state.video.controls = state.originalControls;
    delete window[key];
    return 'exited';
  } catch (_) { return 'rejected'; }
})()
