// Runs before the first paint, from index.html: gives the skeleton the theme and the layout the workbench
// saved, so what shows first already looks like what replaces it. Plain script on purpose: it must not
// wait for the app's bundle.
(function () {
  var root = document.documentElement;
  var theme = "dark";
  try {
    var saved = JSON.parse(localStorage.getItem("idearm.workbench") || "null");
    var state = (saved && saved.state) || {};
    if (state.theme === "light" || state.theme === "midnight") theme = state.theme;
    var layout = state.layout || {};
    var hidden = [];
    if (layout.activityBarVisible === false) hidden.push("rail");
    if (layout.sideBarVisible === false) hidden.push("side");
    if (layout.bottomVisible === false) hidden.push("panel");
    if (layout.statusBarVisible === false) hidden.push("status");
    root.dataset.skeletonHidden = hidden.join(" ");
    if (typeof layout.sideBarWidth === "number") root.style.setProperty("--skeleton-side", layout.sideBarWidth + "px");
    if (typeof layout.bottomHeight === "number") root.style.setProperty("--skeleton-panel", layout.bottomHeight + "px");
  } catch (error) {
    // Nothing saved that can be read: the default theme and layout.
  }
  root.dataset.theme = theme;
})();
