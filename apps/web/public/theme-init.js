(() => {
  try {
    const html = document.documentElement;
    let raw = window.localStorage.getItem("chess2gm.pref.theme");
    let theme = null;
    if (raw !== null) {
      try {
        theme = JSON.parse(raw);
      } catch {
        theme = raw;
      }
    }
    if (theme !== "light" && theme !== "dark" && theme !== "system") {
      const legacy = window.localStorage.getItem("c2gm-annotated-theme");
      if (legacy === "day" || legacy === "light") {
        theme = "light";
        window.localStorage.setItem(
          "chess2gm.pref.theme",
          JSON.stringify("light"),
        );
      } else if (legacy === "evening" || legacy === "dark") {
        theme = "dark";
        window.localStorage.setItem(
          "chess2gm.pref.theme",
          JSON.stringify("dark"),
        );
      } else if (legacy === "system") {
        theme = "system";
        window.localStorage.setItem(
          "chess2gm.pref.theme",
          JSON.stringify("system"),
        );
      }
    }
    if (theme === "light") {
      html.dataset.theme = "light";
    } else if (theme === "dark") {
      html.dataset.theme = "dark";
    } else {
      delete html.dataset.theme;
    }

    const prefsRaw = window.localStorage.getItem("c2gm:workbench-prefs");
    if (prefsRaw) {
      const prefs = JSON.parse(prefsRaw);
      if (prefs && typeof prefs === "object") {
        if (prefs.boardType && prefs.boardType !== "wood") {
          html.dataset.boardType = String(prefs.boardType);
        }
        if (prefs.boardSwatch && prefs.boardSwatch !== "walnut") {
          html.dataset.board = String(prefs.boardSwatch);
        }
        if (prefs.coordsMode && prefs.coordsMode !== "frame") {
          html.dataset.coords = String(prefs.coordsMode);
        }
        if (prefs.motionPref === "off") {
          html.dataset.motion = "off";
        }
      }
    }
  } catch {
    // Storage may be unavailable under strict privacy modes.
  }
})();
