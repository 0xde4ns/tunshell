import { useEffect } from "react";
import { heart, logoGithub, closeCircleOutline, clipboardOutline } from "ionicons/icons";
import { createGlobalStyle } from "styled-components";
import "@xterm/xterm/css/xterm.css";
import "highlight.js/styles/obsidian.css";
import { COLOURS } from "../theme/colours";

const Reset = createGlobalStyle`
  html, body {
    padding: 0;
    margin: 0;
    background: ${COLOURS.TAN3};
    color: ${COLOURS.OFF_WHITE};
  }

  html, body, #__next {
    height: 100%;
  }
`;

const Typography = createGlobalStyle`
  html, body, button {
    font-family: 'Courier Prime', monospace;
  }
`;

export default function MyApp({ Component, pageProps }) {
  useEffect(() => {
    void Promise.all([import("ionicons/components/ion-icon.js"), import("ionicons")]).then(
      ([icon, { addIcons }]) => {
        addIcons({ heart, logoGithub, closeCircleOutline, clipboardOutline });
        icon.defineCustomElement();
      },
    );
  }, []);
  return (
    <>
      <Reset />
      <Typography />
      <Component {...pageProps} />
    </>
  );
}
