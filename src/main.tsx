import { render } from "solid-js/web";
import { Match, Switch } from "solid-js";
import "./design/fonts";
import "./design/tokens.css";
import "./design/components.css";
import { Overlay } from "./surfaces/Overlay";
import { Toast } from "./surfaces/Toast";
import { Countdown, Hugger, Orb } from "./surfaces/Cursor";
import { Panel } from "./surfaces/Panel";
import { CheckIn } from "./surfaces/CheckIn";
import { Window } from "./surfaces/Window";
import { followDisplay } from "./lib/display";
import { followLanguage } from "./lib/i18n";
import { tabbable } from "./lib/keys";

/** One bundle; Rust tells each web view which surface it is (`__SUSTAU_VIEW__`). `?view=` is for previews. */
const view: string = (window as any).__SUSTAU_VIEW__ ?? new URLSearchParams(location.search).get("view") ?? "main";
document.documentElement.dataset.view = view;
followDisplay(); // ACC-3/4/5
followLanguage(); // APP-11
tabbable(); // ACC-2

render(
  () => (
    <Switch>
      <Match when={view === "main"}><Window /></Match>
      <Match when={view === "panel"}><Panel /></Match>
      <Match when={view === "overlay"}><Overlay /></Match>
      <Match when={view === "toast"}><Toast /></Match>
      <Match when={view === "orb"}><Orb /></Match>
      <Match when={view === "countdown"}><Countdown /></Match>
      <Match when={view === "hugger"}><Hugger /></Match>
      <Match when={view === "check-in"}><CheckIn /></Match>
    </Switch>
  ),
  document.getElementById("root")!,
);
