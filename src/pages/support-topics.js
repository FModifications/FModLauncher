export const openBios = {
  title: "Open your BIOS",
  ordered: true,
  items: [
    "Save your work and close your programs. Your PC is about to restart.",
    "Click Open Advanced startup below (or press Start, type Advanced startup and open it), then click Restart now.",
    "Choose Troubleshoot > Advanced options > UEFI Firmware Settings > Restart.",
    "No UEFI Firmware Settings option? Restart and tap Del, F2 or F10 (laptops: F2, F10 or Esc) as soon as the PC turns on.",
  ],
};

export const saveBios = "Set it to Enabled, then press F10 and choose Yes to save and exit. Windows starts again by itself.";

export const supportTopics = [
  {
    id: "memory-integrity",
    title: "Turn on Memory Integrity",
    summary: 'You see "FMod needs Memory Integrity" when you launch.',
    keywords: "core isolation hvci memory integrity you can't play windows security",
    intro: "FMod requires Memory Integrity. You can turn it on in Windows Security under Core isolation.",
    sections: [
      {
        title: "Turn it on",
        ordered: true,
        items: [
          "Click Open Core isolation below, or press Start, type Core isolation and open it.",
          "Turn on the Memory integrity switch. If Windows asks whether to allow the change, click Yes.",
          "Restart your PC when Windows asks you to. Memory Integrity only starts after a restart.",
          "Open the FMod launcher and press Launch.",
        ],
      },
      {
        title: "If the switch won't turn on",
        items: [
          "Windows says to resolve driver incompatibilities and shows a Review incompatible drivers link. Click it to see the driver names.",
          "Update the software that installed the driver, then check Windows Security again.",
          "Restart your PC, then try the switch again.",
          'The page says "Page not available"? CPU virtualization is off in your BIOS. Follow Turn on virtualization below first.',
        ],
      },
    ],
    note: "Memory Integrity can cost a little FPS on older CPUs. On newer PCs the difference is usually small.",
    actions: [{ label: "Open Core isolation", target: "windows:coreisolation" }],
    videos: [
      { id: "qyIVQ-9HFtg", title: "How to Enable or Disable Core Isolation Memory Integrity in Windows 11", channel: "Tech Upskill" },
      { id: "gVAmvNdDLTE", title: "How to Enable Core isolation Memory integrity on Windows 10/11", channel: "SKV_TutorialForTech" },
      { id: "2BrR--0478s", title: "How to Fix Incompatible Drivers Error for Memory Integrity in Windows 11", channel: "Tricknology" },
    ],
  },
  {
    id: "virtualization",
    title: "Turn on virtualization (SVM / VT-x)",
    summary: 'You see "CPU virtualization is off in your BIOS", or Core isolation says "Page not available".',
    keywords: "virtualization svm vt-x amd-v intel bios uefi page not available",
    intro: "Memory Integrity needs CPU virtualization. Check its status in Task Manager before changing firmware settings.",
    sections: [
      {
        title: "Check if it's on",
        items: [
          "Press Ctrl + Shift + Esc to open Task Manager, open the Performance tab and click CPU. Under the graph it says Virtualization: Enabled or Disabled.",
        ],
      },
      openBios,
      {
        title: "Find the setting",
        items: [
          "On AMD systems, look for SVM Mode or AMD-V in the advanced CPU settings.",
          "Intel CPUs call it Intel Virtualization Technology (or VT-x), usually under Advanced > CPU Configuration.",
          "Laptops (HP, Dell, Lenovo, Acer and others) usually list Virtualization Technology under Configuration, Advanced or Security.",
          'Still can\'t find it? Search your PC or motherboard model + "enable virtualization".',
        ],
      },
      {
        title: "Save and finish",
        ordered: true,
        items: [saveBios, "Turn on Memory Integrity (see the guide above) and restart your PC.", "Open the FMod launcher and press Launch."],
      },
    ],
    actions: [{ label: "Open Advanced startup", target: "windows:recovery" }],
    videos: [
      { id: "vsEJpJ1_x-E", title: "How to Enable Virtualization in BIOS (Intel VT-x & AMD SVM)", channel: "Memory" },
      { id: "WOA26WyxYI0", title: "Enable Virtualization in Asus motherboard BIOS for AMD CPUs", channel: "johndripperGaming" },
      { id: "vyjWTXQW9x8", title: "Enable virtualization SVM Mode on an MSI B550 Tomahawk", channel: "SavebyGrace" },
      { id: "fpHEbny3Mhs", title: "Enable virtualization (SVM Mode) on a Gigabyte AMD motherboard", channel: "D&JHowTo" },
      { id: "co2b3RjMQeQ", title: "How to Enable Intel VT-X or Intel Virtualization Technology from BIOS", channel: "Sandeep Singh" },
    ],
  },
  {
    id: "tpm",
    title: "Turn on TPM 2.0",
    summary: 'You see "FMod on PC needs TPM 2.0" when you launch.',
    keywords: "tpm ftpm ptt platform trust technology security chip bios",
    intro: "FMod requires TPM 2.0. Check its status in Windows before opening your BIOS.",
    sections: [
      {
        title: "Check if it's on",
        items: ["Run tpm.msc. Look for “The TPM is ready for use” and Specification Version 2.0."],
      },
      openBios,
      {
        title: "Find the setting",
        items: [
          "On AMD systems, look for AMD fTPM or Firmware TPM in the security or trusted computing settings.",
          "On Intel systems, look for Intel PTT or Platform Trust Technology in the security or firmware settings.",
          "Laptops usually list it under Security as TPM, Security Chip or Trusted Platform Module.",
        ],
      },
      {
        title: "Save and finish",
        ordered: true,
        items: [saveBios, "Open the FMod launcher and press Launch."],
      },
    ],
    actions: [{ label: "Open Advanced startup", target: "windows:recovery" }],
    videos: [
      { id: "symY8WBMsF0", title: "How to Enable TPM 2.0 in BIOS for Windows 11 (Intel PTT & AMD fTPM)", channel: "Memory" },
      { id: "5qfrqvs0ry8", title: "How to enable TPM in UEFI BIOS (AMD & Intel motherboards)", channel: "Tekknological" },
    ],
  },
  {
    id: "blocked-files",
    title: "Windows blocked an FMod file",
    summary: 'You see "Bad Image", error 0xc0e90002, or "Smart App Control blocked an app".',
    keywords: "bad image 0xc0e90002 smart app control blocked redirect.dll x3daudio vivox",
    intro: "Check the file and publisher shown in the Windows Security message before continuing.",
    sections: [
      {
        title: "Check the blocked file",
        ordered: true,
        items: [
          "Record the filename, publisher and error code from Windows Security.",
          "Open Download and choose Verify & Repair to check the file against the published release.",
          "If Windows still blocks it, leave protection enabled and send the filename and error code to FMod support.",
        ],
      },
    ],
    actions: [{ label: "Open the FMod Discord", target: "discord" }],
    videos: [],
  },
  {
    id: "anti-cheat",
    title: "Easy Anti-Cheat problems",
    summary: 'Anti-cheat errors, "untrusted file" warnings, or the game closing when it starts.',
    keywords: "eac easy anti-cheat untrusted file corrupted closes crash banned",
    intro: "FMod on PC runs with Easy Anti-Cheat. Most of its errors have a quick fix.",
    sections: [
      {
        title: "Fixes by message",
        items: [
          "Open Download, choose Verify & Repair, then launch again to check Easy Anti-Cheat for FMod.",
          '"Untrusted system file" or a corrupted game file: open the Download tab and click Verify & Repair, then launch again.',
          "The game closes as soon as it starts: close macro tools, injectors, FPS unlockers and mod menus, then launch again.",
          '"You can\'t play on FMod": the window says exactly what to fix. Use the Memory Integrity, virtualization or TPM guide above.',
          "Banned and think it's a mistake? Ask the staff in the FMod Discord.",
        ],
      },
    ],
    actions: [{ label: "Open the FMod Discord", target: "discord" }],
    videos: [],
  },
  {
    id: "purchases",
    title: "Purchases and subscriptions",
    summary: "When your purchase and Discord role arrive, and how to cancel a subscription.",
    keywords:
      "buy store stripe payment bundle starter supporter og exclusives discord role donator bronze silver gold ultimate subscription crew pro full locker cancel refund v-bucks",
    intro: "Everything in the Store is paid on Stripe Checkout in your browser. Your card details go straight to Stripe; FMod never sees them.",
    sections: [
      {
        title: "Good to know",
        items: [
          "Your purchase is added the next time you start FMod on PC. If the game is open, close it and launch again.",
          "Everything in the Store is a one-time purchase. Each offer lists what you get.",
          "Every Store purchase includes a Discord role: Starter Pack is Bronze Donator, Supporter Pack and OG Bundle are Silver Donator, " +
            "Exclusives Bundle is Gold Donator, and Full Locker is Ultimate Donator.",
          "To get your role, join the FMod Discord with the Discord account linked to your FMod account. You get it the next time you start FMod.",
          "Subscriptions are no longer sold. If you still have one, you keep your perks until the end of the month you've paid for.",
          "To cancel a subscription, choose Manage subscription under Your plan in the FMod Store, then Cancel subscription on the website. " +
            "You can't resume it later.",
          "Still missing something after restarting FMod? Ask in the FMod Discord and include the email from your receipt.",
        ],
      },
    ],
    actions: [
      { label: "Open the FMod Store", target: "store" },
      { label: "Open the FMod Discord", target: "discord" },
    ],
    videos: [],
  },
  {
    id: "downloads",
    title: "Download and launch problems",
    summary: "Downloads stuck, files missing, or the game won't start.",
    keywords: "download stuck verify repair missing files antivirus install folder launch",
    intro: "Most download and launch problems are fixed by repairing the game files.",
    sections: [
      {
        title: "Try these in order",
        ordered: true,
        items: [
          "Open the Download tab and check the install folder is on a drive with enough free space.",
          "Click Verify & Repair to fix missing or broken files.",
          "If your antivirus quarantines the repaired file, leave it quarantined and report the filename and detection to FMod support.",
          "Still stuck? Close and reopen the launcher, then try again.",
        ],
      },
    ],
    actions: [{ label: "Open the FMod Discord", target: "discord" }],
    videos: [],
  },
];
