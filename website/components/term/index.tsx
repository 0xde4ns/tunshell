import React, { useRef, useEffect, useState } from "react";
import type { TerminalEmulator as TerminalEmulatorInterface } from "../../services/wasm-client";
import * as Styled from "./styled";

export interface TerminalEmulatorProps {
  fullScreen?: boolean;
  onEmulatorInitialised?: (emulator: TerminalEmulatorInterface, term: import("@xterm/xterm").Terminal) => void;
  onClose?: () => void;
  children?: React.ReactNode;
}

export const TerminalEmulator = ({
  fullScreen,
  onClose = () => {},
  onEmulatorInitialised = () => {},
  children
}: TerminalEmulatorProps) => {
  const viewportRef = useRef<HTMLDivElement | null>(null);

  const [term, setTerm] = useState<import("@xterm/xterm").Terminal>();
  const [fitAddon, setFitAddon] = useState<import("@xterm/addon-fit").FitAddon>();

  useEffect(() => {
    const viewport = viewportRef.current;
    if (!viewport) return;

    let disposed = false;
    let terminal: import("@xterm/xterm").Terminal | undefined;
    void (async () => {
      const [{ Terminal }, { FitAddon }] = await Promise.all([
        import("@xterm/xterm"), import("@xterm/addon-fit"),
      ]);
      if (disposed) return;

      terminal = new Terminal({ logLevel: "debug" });
      const addon = new FitAddon();
      terminal.loadAddon(addon);
      terminal.open(viewport);
      terminal.writeln("Welcome to the tunshell web terminal\r\n", () => {
        if (disposed) return;
        setTerm(terminal);
        setFitAddon(addon);
        terminal?.focus();
      });
    })().catch((error) => {
      if (!disposed) console.error("Could not initialise the web terminal", error);
    });

    return () => {
      disposed = true;
      terminal?.dispose();
    };
  }, []);

  useEffect(() => {
    if (term) initialiseEmulatorWasmInterface();
  }, [term]);

  useEffect(() => {
    if (!fitAddon) return;
    const resize = () => fitAddon.fit();
    resize();
    window.addEventListener("resize", resize);
    return () => window.removeEventListener("resize", resize);
  }, [fitAddon]);

  const initialiseEmulatorWasmInterface = () => {
    const emulator: TerminalEmulatorInterface = {
      data: () =>
        new Promise<string>((resolve) => {
          const stop = term.onData((data) => {
            resolve(data);
            stop.dispose();
          });
        }),
      resize: () =>
        new Promise<Uint16Array>((resolve) => {
          const stop = term.onResize((size) => {
            resolve(new Uint16Array([size.cols, size.rows]));
            stop.dispose();
          });
        }),
      write: (data) => new Promise<void>((resolve) => term.write(data, () => resolve())),
      size: () => new Uint16Array([term.cols, term.rows]),
      clone: () => ({ ...emulator }),
    };

    onEmulatorInitialised(emulator, term);
  };

  if (fullScreen) {
    return (
      <Styled.FullScreenWrapper>
        <Styled.Overlay />

        <Styled.Term>
          <Styled.Close onClick={() => onClose()}>
            <ion-icon name="close-circle-outline" />
          </Styled.Close>
          <Styled.TermViewport ref={viewportRef} />
        </Styled.Term>
        {children}
      </Styled.FullScreenWrapper>
    );
  } else {
    return <Styled.Term ref={viewportRef} />;
  }
};
