// Runs right after the skeleton of index.html is in the page: tells the shell, which shows the window that
// it created hidden. In a browser there is no shell to tell.
//
// A window that starts maximized has no space at its edges (tokens.css): the page learns it first, so
// nothing moves once the window shows.
(function () {
  var shell = window.__TAURI_INTERNALS__;
  if (!shell || !shell.invoke) return;
  var painted = function () {
    shell.invoke("startup_painted", { pageMs: performance.now() }).catch(function () {});
  };
  var label = shell.metadata && shell.metadata.currentWindow && shell.metadata.currentWindow.label;
  shell
    .invoke("plugin:window|is_maximized", { label: label })
    .then(function (maximized) {
      document.documentElement.toggleAttribute("data-window-filled", maximized === true);
    })
    .catch(function () {})
    .then(painted);
})();
