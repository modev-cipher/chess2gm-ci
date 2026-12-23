import { appBar, bindBar } from "../../js/ui/common.js";

const shell = document.getElementById("shell");
shell.innerHTML = appBar("progress");
for (const link of shell.querySelectorAll("a")) {
  const oldPath = link.getAttribute("href");
  link.setAttribute(
    "href",
    oldPath === "progress.html" ? "./" : "../../" + oldPath,
  );
}
shell.querySelector(".wordmark").setAttribute("aria-label", "chess2gm Today");
bindBar(shell);
