import { openBios, saveBios } from "./support-topics.js";

const restartStep = "Use Restart, not Shut down. With Fast Startup on, Shut down does not fully restart Windows.";
const coreIsolation = { label: "Open Core isolation", target: "windows:coreisolation" };
const resetCommands = [
  String.raw`reg delete "HKLM\SOFTWARE\Policies\Microsoft\Windows\DeviceGuard" /f`,
  String.raw`reg add "HKLM\SYSTEM\CurrentControlSet\Control\DeviceGuard" /v EnableVirtualizationBasedSecurity /t REG_DWORD /d 1 /f`,
  String.raw`reg add "HKLM\SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity" /v Enabled /t REG_DWORD /d 1 /f`,
];

export const integrityCauses = {
  running: {
    title: "Memory Integrity is running",
    intro: "Memory Integrity is on and running on this PC. FMod can launch.",
    sections: [],
    actions: [],
  },
  restart: {
    title: "Memory Integrity is on, but not running yet",
    intro: "It was turned on since your last restart. It only starts running after a restart.",
    sections: [{ title: "Fix", ordered: true, items: [restartStep, "Check again here, then press Launch."] }],
    actions: [],
    guide: "memory-integrity",
  },
  off: {
    title: "Memory Integrity is off",
    intro: "FMod only launches when Memory Integrity is running.",
    sections: [
      {
        title: "Turn it on",
        ordered: true,
        items: [
          "Click Open Core isolation below, or press Start, type Core isolation and open it.",
          "Turn on the Memory integrity switch. If Windows asks whether to allow the change, click Yes.",
          `Restart your PC. ${restartStep}`,
          "Check again here, then press Launch.",
        ],
      },
    ],
    actions: [coreIsolation],
    guide: "memory-integrity",
  },
  virtualization: {
    title: "CPU virtualization is off in your BIOS",
    intro: 'Memory Integrity cannot run without it. This is also why Core isolation says "Page not available".',
    sections: [
      openBios,
      {
        title: "Find the setting",
        items: [
          "Intel: Intel Virtualization Technology / VT-x, usually under Advanced > CPU Configuration.",
          "AMD: SVM Mode, usually under Advanced > CPU Configuration (OC tweaker on some boards).",
          "A BIOS update or reset often turns it off again.",
        ],
      },
      { title: "Save and finish", ordered: true, items: [saveBios, "Turn on Memory Integrity and restart your PC."] },
    ],
    actions: [{ label: "Open Advanced startup", target: "windows:recovery" }],
    guide: "virtualization",
  },
  policy: {
    title: "A policy or tweak tool switched Memory Integrity off",
    intro: 'Core isolation may say "This setting is managed by your administrator" or show the switch greyed out.',
    sections: [
      {
        title: "Fix",
        ordered: true,
        items: [
          "Uninstall the FPS optimizer or undo the debloat script or tweak that changed it.",
          "Open PowerShell as administrator and run the commands below.",
          "Restart your PC, turn on Memory integrity in Core isolation, then restart again.",
        ],
        commands: resetCommands,
      },
    ],
    note: "On a work or school PC this is set by your organization, and you should not change it.",
    actions: [coreIsolation],
    guide: "memory-integrity",
  },
  hypervisor: {
    title: "The Windows hypervisor is not starting",
    intro: 'Windows did not start the hypervisor Memory Integrity runs on. Android emulators, old virtual-machine apps and "game boosters" turn it off.',
    sections: [
      {
        title: "Fix",
        ordered: true,
        items: [
          "Haven't restarted since turning it on? Restart first, then check again.",
          "Open PowerShell as administrator and run the commands below. If the first says Off, the second sets it back to Auto.",
          `Restart your PC. ${restartStep}`,
          "If an emulator or tool turns it Off again, that tool is the cause.",
        ],
        commands: ['bcdedit /enum "{current}" | Select-String hypervisorlaunchtype', "bcdedit /set hypervisorlaunchtype auto"],
      },
    ],
    actions: [],
    guide: "memory-integrity",
  },
  driver: {
    title: "Windows turned Memory Integrity off at startup",
    intro: "It is switched on, but Windows did not start it. Usually RGB, fan, overclock or peripheral software reinstalled a driver not built for it.",
    sections: [
      {
        title: "Fix",
        ordered: true,
        items: [
          "Haven't restarted since turning it on? Restart first, then check again.",
          "Click Open Core isolation. If Review incompatible drivers shows up, click it and note the file name (for example RTCore64.sys).",
          "Update or remove the program it belongs to, or stop it from starting with Windows.",
          `Restart your PC. ${restartStep}`,
          "Check again here. Still off with no driver listed? Ask on Discord.",
        ],
      },
    ],
    actions: [coreIsolation],
    guide: "memory-integrity",
  },
};
