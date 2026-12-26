// Runs right after the skeleton of index.html is in the page: tells the shell, which shows the window that
// it created hidden. In a browser there is no shell to tell.
(function () {
  var shell = window.__TAURI_INTERNALS__;
  if (shell && shell.invoke) shell.invoke("startup_painted", { pageMs: performance.now() }).catch(function () {});
})();
