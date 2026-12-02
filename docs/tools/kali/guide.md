# Kali Linux Security Tools — Practical Field Guide

> **Scope:** This is a practical learning guide to commonly used Kali tools for ethical security testing, CTFs, labs, and systems you own or are explicitly authorised to assess. It is **not** a complete catalogue of every package in Kali. Kali ships thousands of packages and its catalogue changes over time.
>
> **Safety rule:** Only scan, test, capture, crack, or exploit systems where you have clear permission. Use intentionally vulnerable labs (for example, OWASP Juice Shop, DVWA, Metasploitable, or a CTF target) for practice. Do not treat a tool's availability as permission to use it.

## How to read each entry

- **What it does:** The problem the tool helps solve.
- **How it works:** The basic mechanism, without assuming you already know the topic.
- **Use it when:** A practical situation where it is a good fit.

---

# 1. Reconnaissance and information gathering

Reconnaissance is the process of learning what systems, services, domains, and public information exist before testing them.

### Nmap
- **What it does:** Discovers hosts, open ports, services, and some service or operating-system details.
- **How it works:** Sends network probes and interprets the replies. Service/version detection compares responses against known fingerprints; optional scripts perform additional checks.
- **Use it when:** Mapping an authorised lab network, checking which services a test machine exposes, or validating that a firewall is behaving as expected.

### RustScan
- **What it does:** Quickly identifies likely open TCP ports and can hand results to Nmap for deeper inspection.
- **How it works:** Uses highly concurrent connection attempts to test many ports, then optionally invokes Nmap against the discovered ports.
- **Use it when:** You need a quick first pass across a lab target. Use Nmap afterwards to understand the services; speed alone does not provide a full assessment.

### arp-scan
- **What it does:** Finds devices on the same local IPv4 network segment.
- **How it works:** Sends ARP requests and records the IP/MAC addresses that answer. ARP normally stays within the local broadcast domain.
- **Use it when:** Identifying machines on your own home lab or a permitted local network.

### netdiscover
- **What it does:** Discovers live devices on a local network and displays their IP and MAC addresses.
- **How it works:** Uses ARP-based active discovery or observes ARP traffic, depending on its mode.
- **Use it when:** You want a simple local-network inventory, especially in a small lab.

### whois
- **What it does:** Retrieves public domain or IP registration information when that information is available.
- **How it works:** Queries the relevant WHOIS service or registry and displays registration records.
- **Use it when:** Researching domain ownership, registrar details, registration dates, or network allocation. Privacy services and registry policies can hide information.

### dig
- **What it does:** Queries DNS records such as A, AAAA, MX, NS, TXT, and CNAME.
- **How it works:** Sends DNS questions to a resolver or authoritative name server and displays the response.
- **Use it when:** Troubleshooting DNS, mapping a domain's public DNS setup, or checking records relevant to a permitted assessment.

### dnsrecon
- **What it does:** Automates several DNS information-gathering checks.
- **How it works:** Queries DNS records and can perform permitted forms of name/record enumeration and zone-transfer checks.
- **Use it when:** Auditing DNS configuration for a domain you own or are authorised to test.

### theHarvester
- **What it does:** Collects publicly available information such as email addresses, names, hosts, and subdomains from supported sources.
- **How it works:** Uses search engines and other public data sources/APIs, then aggregates the results.
- **Use it when:** Building an initial public-information picture of an organisation during an approved OSINT exercise. Results can be stale or incomplete.

### Amass
- **What it does:** Maps an organisation's domain and subdomain attack surface.
- **How it works:** Combines passive data sources with DNS techniques and other discovery methods to identify and relate domain names.
- **Use it when:** Performing structured asset discovery for domains in scope. Keep active techniques within the engagement's permitted scope.

### Subfinder
- **What it does:** Finds subdomains, primarily through passive sources.
- **How it works:** Queries configured public data providers and aggregates discovered subdomain names.
- **Use it when:** You need a quick passive subdomain list before validating which hosts are actually live.

### Sherlock
- **What it does:** Checks whether a username appears on many public websites and social platforms.
- **How it works:** Tests site-specific profile URL patterns and interprets HTTP responses.
- **Use it when:** Conducting a consent-based OSINT exercise or investigating a username you are authorised to research. A match is not proof that two accounts belong to the same person.

### Maltego
- **What it does:** Helps visualise relationships between entities such as domains, IPs, people, email addresses, and organisations.
- **How it works:** Uses transforms to query data sources and turns results into a link-analysis graph.
- **Use it when:** You need to organise and explore a large OSINT dataset. Some transforms and data sources require accounts or paid access.

### WhatWeb
- **What it does:** Identifies technologies used by a website, such as web servers, frameworks, CMS platforms, and JavaScript libraries.
- **How it works:** Inspects HTTP responses, headers, cookies, page content, and known technology fingerprints.
- **Use it when:** Profiling an authorised web application before manual testing. Fingerprints are clues, not guaranteed identification.

---

# 2. Web application testing

These tools help inspect how a website behaves, discover content and parameters, and test for common web security weaknesses.

### Burp Suite
- **What it does:** An intercepting proxy and web application testing workbench.
- **How it works:** Your browser sends traffic through Burp. You can inspect and edit HTTP requests and responses, replay requests, map an application, and run supported tests.
- **Use it when:** Learning web security, manually testing login flows, sessions, access control, input validation, and API endpoints. The Community and Professional editions have different features.

### OWASP ZAP
- **What it does:** An open-source web application proxy and security testing tool.
- **How it works:** Sits between browser and site, records HTTP traffic, builds a site tree, and provides passive and active scanning features.
- **Use it when:** Learning web testing with a free tool, exploring an application, or running authorised baseline checks. Active scans can change application state or create load.

### Caido
- **What it does:** A modern web traffic interception and testing environment.
- **How it works:** Proxies browser traffic, lets you inspect and modify requests, organise findings, and use extensions/workflows.
- **Use it when:** You prefer a focused alternative to Burp for manual web and API testing. Feature availability depends on its edition and current release.

### ffuf
- **What it does:** A fast web fuzzer used to discover hidden paths, virtual hosts, parameters, and other values.
- **How it works:** Substitutes a marker in a request with words or candidate values from a wordlist, sends requests, then filters responses by status, size, words, or other properties.
- **Use it when:** Testing a web application you own or have permission to assess for unlinked content or parameter behaviour.

### Gobuster
- **What it does:** Discovers web directories/files, DNS subdomains, and virtual hosts.
- **How it works:** Tries candidate names from a wordlist and checks the server or DNS response for evidence that a candidate exists.
- **Use it when:** Performing straightforward content or subdomain discovery in a lab. Choose wordlists carefully to avoid unnecessary load.

### Feroxbuster
- **What it does:** Performs recursive content discovery on web servers.
- **How it works:** Requests candidate paths from a wordlist and can recursively scan discovered directories, filtering results by response characteristics.
- **Use it when:** Mapping a site's exposed content during an authorised test. Recursive scans can generate many requests.

### Dirsearch
- **What it does:** Finds hidden directories and files on web servers.
- **How it works:** Sends HTTP requests for candidate paths from wordlists and identifies interesting response codes and patterns.
- **Use it when:** You want a directory-discovery tool with configurable extensions, headers, and filtering.

### Nikto
- **What it does:** Checks web servers for known risky files, outdated components, and common server misconfigurations.
- **How it works:** Runs a database of HTTP checks against the target and reports responses that may indicate issues.
- **Use it when:** Performing a quick authorised web-server hygiene check. Its findings need manual validation and it can be noisy.

### Nuclei
- **What it does:** Runs template-based checks for known vulnerabilities, exposures, and misconfigurations.
- **How it works:** Loads YAML templates that describe requests or other checks, executes them against targets, and reports matches.
- **Use it when:** Repeating approved checks across a set of test assets. Review templates and scope before running them; templates vary in impact and reliability.

### WPScan
- **What it does:** Assesses WordPress sites for version information, themes, plugins, users, and known issues.
- **How it works:** Fingerprints WordPress components and compares discovered versions or behaviours with vulnerability data.
- **Use it when:** Auditing a WordPress installation you own or are authorised to test. Some vulnerability intelligence features use an API token.

### sqlmap
- **What it does:** Automates testing for SQL injection and, where applicable, demonstrates the impact of a vulnerable database query.
- **How it works:** Sends modified HTTP parameters and analyses response differences, errors, timing, and database-specific behaviour.
- **Use it when:** Validating suspected SQL injection in a deliberately vulnerable lab or authorised assessment. It can issue intrusive requests and alter data if misused; start with safe detection settings.

### Arjun
- **What it does:** Discovers hidden HTTP parameters.
- **How it works:** Sends requests containing candidate parameter names and analyses response differences to identify parameters the application may process.
- **Use it when:** Testing an API or web endpoint where undocumented parameters may affect behaviour.

### WAFW00F
- **What it does:** Attempts to identify whether a web application is protected by a web application firewall and which product it may be.
- **How it works:** Sends a set of probes and compares the responses with known WAF fingerprints.
- **Use it when:** Documenting the defensive technology in an authorised web assessment. Fingerprinting can be wrong or obscured.

---

# 3. Network analysis and traffic inspection

Network analysis is about understanding what devices are communicating, which protocols they use, and what is travelling across a network.

### Wireshark
- **What it does:** A graphical packet analyser for inspecting network traffic.
- **How it works:** Captures packets from an interface or opens a PCAP file, decodes protocol layers, and lets you filter and inspect conversations.
- **Use it when:** Learning TCP/IP, debugging connectivity, analysing DNS/HTTP/TLS metadata, or investigating a supplied CTF packet capture.

### tcpdump
- **What it does:** Captures and displays packets from the command line.
- **How it works:** Uses packet-capture interfaces and filter expressions to select traffic, optionally saving it to a PCAP file.
- **Use it when:** Capturing traffic on a headless server, collecting a small reproducible trace, or filtering before opening a capture in Wireshark.

### tshark
- **What it does:** Wireshark's command-line packet analyser.
- **How it works:** Uses Wireshark's protocol dissectors and display filters but prints structured results in a terminal or export format.
- **Use it when:** Automating packet analysis, extracting fields, or processing PCAPs in scripts.

### Netcat / Ncat
- **What it does:** Reads and writes data over TCP or UDP connections; often described as a network Swiss-army knife.
- **How it works:** Opens a network socket and passes bytes between the socket and standard input/output.
- **Use it when:** Testing whether a lab port is reachable, manually interacting with a simple text protocol, or moving test data between authorised lab machines. It is not an encrypted remote shell.

### Socat
- **What it does:** Connects two data channels, such as TCP sockets, UDP sockets, files, terminals, and pipes.
- **How it works:** Creates a bidirectional relay between two endpoints and can apply options such as address binding or transport settings.
- **Use it when:** Debugging network services, building lab relays, or bridging local processes and sockets. Its flexibility also makes configuration mistakes easy.

### Bettercap
- **What it does:** A modular framework for network discovery, traffic inspection, and security testing across supported network technologies.
- **How it works:** Uses modules to observe or interact with network protocols and devices.
- **Use it when:** Studying network exposure and protocol behaviour in an isolated lab. Some modules can intercept or manipulate traffic, so never use them on networks without explicit permission.

### Ettercap
- **What it does:** A network traffic analysis and man-in-the-middle testing suite.
- **How it works:** Can position itself in a traffic path on a local network and inspect or manipulate supported traffic.
- **Use it when:** Understanding ARP and local-network trust weaknesses in a controlled lab. Do not use it to intercept other people's traffic.

### mitmproxy
- **What it does:** An interactive proxy for inspecting and modifying HTTP/HTTPS traffic.
- **How it works:** Routes client requests through a proxy, displays flows, and supports scripts for changing or analysing requests and responses. HTTPS inspection requires the client to trust the proxy certificate.
- **Use it when:** Debugging your own web/API client, understanding application traffic, or testing an app in a controlled environment.

### Kismet
- **What it does:** Monitors wireless networks and can discover Wi-Fi devices and access points.
- **How it works:** Uses compatible wireless adapters in monitor mode to passively observe supported 802.11 traffic and metadata.
- **Use it when:** Auditing your own wireless environment or learning how wireless discovery works. Adapter and driver support matter.

---

# 4. Passwords, hashes, and authentication

A hash is a one-way digest of data. Password auditing tools test candidate passwords and compare their derived hashes with captured hashes. Only audit hashes you are authorised to handle.

### hashid
- **What it does:** Suggests possible hash formats from a supplied hash string.
- **How it works:** Uses structural patterns and known hash characteristics to produce likely matches.
- **Use it when:** Starting a password-related CTF challenge. A guess is not certainty; different algorithms can produce similar-looking strings.

### John the Ripper
- **What it does:** Audits password strength by testing candidate passwords against supported password hashes.
- **How it works:** Applies candidate-generation strategies and computes the relevant hash function, comparing each result with the target hash.
- **Use it when:** Learning password auditing, testing your own password-storage policy, or solving authorised password-hash CTF challenges.

### Hashcat
- **What it does:** Performs high-performance password-hash recovery and auditing, often using GPUs where supported.
- **How it works:** Runs candidate passwords through a selected hash algorithm and compares the output with supplied hashes.
- **Use it when:** Auditing hashes you are permitted to test, especially when you want to benchmark GPU-assisted guessing. Hash type and hardware strongly affect performance.

### Hydra
- **What it does:** Tests username/password combinations against supported network login services.
- **How it works:** Automates authentication attempts and checks whether a service accepts a credential pair.
- **Use it when:** Testing rate limits, lockout policies, or known test credentials on a deliberately configured lab service. Never use it for credential attacks on real accounts.

### Medusa
- **What it does:** A parallel login-auditing tool for supported network services.
- **How it works:** Runs configurable authentication checks across hosts, users, and passwords using service modules.
- **Use it when:** Comparing authentication-audit workflows in a lab. It has the same strict permission requirements as Hydra.

### CeWL
- **What it does:** Builds a custom wordlist from words found on a website.
- **How it works:** Crawls permitted pages and extracts words that meet configured criteria.
- **Use it when:** Demonstrating why organisations should avoid passwords based on public company terminology, or creating a CTF-specific candidate list.

### Crunch
- **What it does:** Generates wordlists from defined character sets and length patterns.
- **How it works:** Enumerates combinations that match the specified pattern.
- **Use it when:** Learning password-space mathematics or generating a small, bounded list for a lab. Large combinations can grow exponentially and consume substantial storage/time.

### SecLists
- **What it does:** A collection of community-maintained wordlists for security testing, including web paths, usernames, passwords, and fuzzing inputs.
- **How it works:** It is data rather than an attack engine; other tools read its text files as candidate input.
- **Use it when:** Supplying test cases to ffuf, Gobuster, password-audit tools, and CTF workflows. Pick a small relevant list instead of blindly using the largest one.

---

# 5. Windows, SMB, and Active Directory assessment

These tools are useful when a lab contains Windows hosts, file sharing, or an Active Directory domain.

### enum4linux-ng
- **What it does:** Collects information exposed by Windows/Samba SMB services.
- **How it works:** Uses SMB and related RPC queries to enumerate items such as shares, users, groups, and domain details when the server permits them.
- **Use it when:** Auditing SMB exposure on an authorised Windows/Samba lab machine.

### smbclient
- **What it does:** A command-line SMB client for listing and accessing shared folders.
- **How it works:** Connects to an SMB server, negotiates a session, authenticates if needed, and performs file/share operations permitted by the server.
- **Use it when:** Verifying share permissions and testing legitimate access to a lab file share.

### NetExec
- **What it does:** A modular network service assessment tool, commonly used for Windows/SMB and Active Directory lab assessments.
- **How it works:** Connects to supported services, checks supplied credentials or configuration, and runs selected enumeration modules.
- **Use it when:** Assessing a Windows lab's authentication and exposure after you have a clearly authorised scope. Treat credential testing and remote execution features as high impact.

### Impacket
- **What it does:** A Python collection of tools and protocol libraries for interacting with Windows network protocols such as SMB, MSRPC, and Kerberos.
- **How it works:** Implements protocol messages in Python so scripts can query or communicate with supported Windows services.
- **Use it when:** Learning Windows protocol behaviour, analysing an AD CTF, or conducting an approved Windows security assessment. The suite contains both benign enumeration and powerful remote-execution capabilities.

### Evil-WinRM
- **What it does:** A client for interacting with Windows machines that expose the WinRM remote-management service.
- **How it works:** Uses the Windows Remote Management protocol to establish an authenticated remote PowerShell session.
- **Use it when:** Connecting to a Windows lab using credentials deliberately provided for the exercise, or validating WinRM access controls.

### BloodHound
- **What it does:** Visualises relationships and permissions in an Active Directory environment to reveal possible privilege paths.
- **How it works:** Ingests directory relationship data collected by supported collectors and models it as a graph that can be queried.
- **Use it when:** Reviewing AD permissions and attack paths in a lab or approved assessment. Collection and analysis must follow the engagement rules.

---

# 6. Wireless security

Wireless testing needs compatible hardware. Many internal laptop Wi-Fi cards do not support monitor mode or packet injection reliably; a supported external adapter may be required.

### Aircrack-ng suite
- **What it does:** A set of tools for assessing 802.11 wireless security and working with wireless captures.
- **How it works:** Its components have separate roles: `airmon-ng` helps manage monitor mode, `airodump-ng` captures wireless metadata/frames, `aireplay-ng` can generate selected test frames, and `aircrack-ng` analyses supported captures for key recovery.
- **Use it when:** Learning Wi-Fi security against your own access point or an isolated wireless lab. Do not capture or interfere with networks you do not own or have permission to test.

### Wifite
- **What it does:** Automates parts of wireless security testing by coordinating other wireless tools.
- **How it works:** Detects wireless targets and orchestrates supported capture and auditing steps based on available adapter capabilities.
- **Use it when:** Learning how wireless-audit workflows fit together in a lab. Automation can obscure what is happening, so learn the underlying Aircrack-ng components too.

### Reaver
- **What it does:** Tests the security of WPS-enabled wireless access points.
- **How it works:** Implements WPS PIN-auditing techniques against access points that expose the relevant protocol behaviour.
- **Use it when:** Checking your own router's WPS exposure in a controlled environment. Prefer disabling WPS when it is not needed; do not test neighbouring networks.

### Wash
- **What it does:** Identifies nearby access points and reports WPS-related information.
- **How it works:** Passively or actively inspects supported wireless management/probe information, depending on mode and adapter.
- **Use it when:** Auditing WPS exposure on your own wireless equipment.

---

# 7. Digital forensics, file analysis, and steganography

Forensics tools help preserve, inspect, and explain digital evidence. Work on copies of evidence and record what you do.

### Autopsy
- **What it does:** A graphical digital-forensics platform for examining disk images and file systems.
- **How it works:** Uses The Sleuth Kit and other modules to parse file systems, index content, recover artefacts, and present findings in a case interface.
- **Use it when:** Investigating a supplied disk image, practising file-system forensics, or organising a forensic case.

### The Sleuth Kit
- **What it does:** A command-line toolkit for analysing disk images and file systems.
- **How it works:** Reads forensic images and extracts file-system structures, metadata, deleted-file information, and timelines without needing to boot the imaged operating system.
- **Use it when:** Doing lower-level disk-image analysis or when you want command-line control beneath Autopsy.

### Volatility 3
- **What it does:** Analyses memory images (RAM captures) to investigate running processes, modules, connections, and other operating-system artefacts.
- **How it works:** Parses memory structures using operating-system-specific symbols and plugins to reconstruct what was present in memory.
- **Use it when:** Investigating a memory-forensics CTF or analysing a lawfully acquired memory image.

### Binwalk
- **What it does:** Identifies and extracts embedded files or data from firmware and other binary blobs.
- **How it works:** Scans for file signatures and known structures, then can carve or extract detected content.
- **Use it when:** Exploring firmware images, embedded-system files, or CTF binaries that may contain appended or nested data.

### Foremost
- **What it does:** Recovers files from raw data based on file signatures.
- **How it works:** Searches a disk image or data stream for known header/footer patterns and carves matching byte ranges into files.
- **Use it when:** Recovering deleted or embedded files from a forensic image when file-system metadata is unavailable. Recovered files may be incomplete.

### ExifTool
- **What it does:** Reads and writes metadata in images, documents, audio, and many other file formats.
- **How it works:** Parses file-format metadata fields such as timestamps, camera details, GPS tags, and author information.
- **Use it when:** Checking metadata in a file-forensics or OSINT challenge. Metadata can be missing, modified, or misleading.

### strings
- **What it does:** Extracts readable text sequences from binary files.
- **How it works:** Scans bytes and prints runs of characters that meet a minimum length or encoding rule.
- **Use it when:** Quickly checking an executable, firmware image, or CTF file for embedded messages, paths, URLs, or clues.

### xxd
- **What it does:** Displays binary data as hexadecimal and can convert hex dumps back into binary data.
- **How it works:** Maps byte values to a readable hex representation, often alongside printable ASCII characters.
- **Use it when:** Inspecting file headers, comparing byte offsets, or understanding encoding and binary structure.

### Steghide
- **What it does:** Hides data inside supported image/audio file formats and can extract data that was hidden with it.
- **How it works:** Embeds or extracts payload data using a steganographic scheme, optionally protected by a passphrase.
- **Use it when:** Solving a CTF that explicitly suggests steghide or testing your own steganography workflow.

### zsteg
- **What it does:** Looks for hidden data in PNG and BMP images.
- **How it works:** Tests image bit planes, colour channels, and pixel-data arrangements for embedded content.
- **Use it when:** Investigating image-steganography CTF files, especially when ordinary metadata checks reveal nothing.

### pdfid and pdf-parser
- **What they do:** Help inspect PDF structure and identify potentially suspicious objects or features.
- **How they work:** `pdfid` counts noteworthy PDF keywords; `pdf-parser` lets you examine the PDF's object structure and streams.
- **Use them when:** Analysing a suspicious or challenge PDF without opening it in a normal viewer first. They assist triage; they do not prove a PDF is safe.

### CyberChef
- **What it does:** A browser-based workbench for encoding, decoding, parsing, compression, hashing, and data transformations.
- **How it works:** You build a sequence of operations (a recipe) and apply it to input data.
- **Use it when:** Solving CTF encoding/decoding tasks, inspecting suspicious strings, or quickly testing data transformations. It is not a substitute for understanding what each operation does.

---

# 8. Reverse engineering and binary exploitation fundamentals

Reverse engineering is about understanding a program without relying on its source code. Start with safe sample binaries and beginner crackmes.

### Ghidra
- **What it does:** A software reverse-engineering suite with disassembly and decompilation.
- **How it works:** Analyses executable formats, identifies code and data, disassembles machine instructions, and produces a C-like decompiler view.
- **Use it when:** Understanding an unknown binary, tracing program logic, or solving reverse-engineering CTF challenges.

### GDB
- **What it does:** The GNU debugger for inspecting and controlling program execution.
- **How it works:** Uses debugging interfaces to pause a process, set breakpoints, inspect registers and memory, and step through instructions.
- **Use it when:** Debugging C/C++ programs, learning memory layout, or analysing a binary in a local lab.

### pwndbg
- **What it does:** Adds security-oriented commands and visualisations to GDB.
- **How it works:** Extends GDB with helpers for registers, stack, heap, memory mappings, and exploit-development concepts.
- **Use it when:** Learning binary exploitation or understanding a crash in a CTF binary.

### radare2
- **What it does:** A command-line framework for disassembly, debugging, and binary analysis.
- **How it works:** Loads executable formats and provides commands for analysing functions, instructions, strings, imports, and control flow.
- **Use it when:** You want a scriptable terminal-based alternative or companion to Ghidra.

### Cutter
- **What it does:** A graphical reverse-engineering interface built around radare2.
- **How it works:** Presents disassembly, graphs, functions, and analysis tools through a desktop UI.
- **Use it when:** You prefer a visual workflow while learning radare2 concepts.

### checksec
- **What it does:** Reports common binary hardening features such as stack canaries, NX, PIE, and RELRO.
- **How it works:** Examines executable metadata and program headers for markers associated with those protections.
- **Use it when:** Triageing a CTF binary or checking how a program was compiled. It reports protections; it does not determine whether a program is exploitable.

### pwntools
- **What it does:** A Python framework for interacting with programs and building repeatable binary-exploitation/CTF scripts.
- **How it works:** Provides abstractions for local processes, sockets, ELF files, packing values, and common exploit-development tasks.
- **Use it when:** Automating interaction with a challenge binary or writing a reproducible solution in a controlled environment.

### ROPgadget
- **What it does:** Searches binaries for instruction sequences, often called gadgets, used when studying return-oriented programming.
- **How it works:** Disassembles executable sections and looks for instruction sequences ending in control-flow instructions such as returns.
- **Use it when:** Studying exploit mitigations and ROP concepts in a deliberately vulnerable CTF binary.

### strace and ltrace
- **What they do:** Trace system calls and library calls made by a process.
- **How they work:** `strace` observes system-call activity; `ltrace` observes calls to dynamically linked libraries where supported.
- **Use them when:** Finding which files, sockets, or operating-system functions a program uses, or debugging unexpected behaviour.

### objdump and readelf
- **What they do:** Display information about object files and executables.
- **How they work:** `objdump` can disassemble code and show sections/symbols; `readelf` parses ELF headers, segments, sections, and symbol tables.
- **Use them when:** Learning ELF structure, checking imports/sections, or performing first-pass binary triage.

---

# 9. Vulnerability assessment and exploitation frameworks

These tools can have significant impact. Use them only against explicitly authorised targets and understand what a module does before running it.

### Greenbone / GVM (often called OpenVAS)
- **What it does:** Provides vulnerability scanning and management for systems and services.
- **How it works:** Runs a scanner with vulnerability tests (VTs), compares observed services/configurations with known checks, and organises findings in reports.
- **Use it when:** Performing an approved vulnerability assessment across lab machines or assets you manage. Feed quality and scan configuration affect results; validate important findings.

### Metasploit Framework
- **What it does:** A framework for organising and validating security tests, including exploit modules, auxiliary checks, and payload-generation components.
- **How it works:** Modules implement interactions with specific services or vulnerabilities; the framework manages target settings, sessions, and results.
- **Use it when:** Learning how a known vulnerability is validated in a lab or reproducing a finding in an authorised engagement. Never run an exploit module on a system without explicit approval.

### SearchSploit
- **What it does:** Searches a local copy of the Exploit Database for public exploit references and proof-of-concept code.
- **How it works:** Matches search terms against locally indexed exploit titles and metadata.
- **Use it when:** Researching a product/version found during an assessment. A matching exploit is not proof that the target is vulnerable; verify version, configuration, and applicability.

### msfvenom
- **What it does:** A Metasploit utility for generating and transforming test payload files.
- **How it works:** Combines payload definitions with output formats and optional encoders/templates.
- **Use it when:** In a permitted malware-analysis or exploitation lab where payload generation is part of the exercise. Treat generated files as dangerous and keep them isolated; this is not a general-purpose file converter.

---

# 10. Everyday support tools you should know

You will use these constantly. They are not all “hacking tools”, but they make security work possible.

| Tool | What it is useful for | Basic working idea | When to reach for it |
|---|---|---|---|
| `curl` | Making HTTP/API requests | Sends requests and prints responses | Checking an API endpoint or reproducing a web request |
| `wget` | Downloading files | Retrieves files over supported network protocols | Downloading a lab file or public test artefact |
| `ssh` | Secure remote administration | Creates an encrypted remote shell/session | Managing your own lab VMs and servers |
| `openssl` | TLS, certificates, hashes, and crypto utilities | Implements common cryptographic operations and protocol diagnostics | Inspecting certificates or learning TLS basics |
| `jq` | Reading and transforming JSON | Queries JSON with filter expressions | Filtering API output and tool results |
| `grep` | Searching text | Finds lines matching a pattern | Searching logs, source code, and scan output |
| `find` | Locating files | Traverses directory trees and applies predicates | Finding files by name, type, or timestamp |
| `file` | Identifying file types | Examines file signatures and structure | Checking an unknown CTF attachment before opening it |
| `xxd` | Hex inspection | Displays bytes in hexadecimal | Looking at file headers and binary data |
| `tmux` | Persistent terminal sessions | Multiplexes terminal panes and sessions | Keeping long-running lab tasks organised |
| `git` | Version control | Stores tracked changes as commits | Saving scripts, notes, and CTF solutions |
| `python3` | Scripting and automation | Runs Python programs and libraries | Parsing output, writing small helpers, and automating repeatable tasks |

---

# 11. A sensible learning order

Do not try to learn every tool at once. Learn the workflow first, then add specialist tools as a challenge requires them.

1. **Linux basics:** terminal navigation, permissions, processes, pipes, `grep`, `find`, `curl`, `ssh`, and `git`.
2. **Networking fundamentals:** IP addresses, ports, TCP/UDP, DNS, HTTP, TLS, and basic routing.
3. **Recon:** `nmap`, `dig`, `whois`, `arp-scan`, and `WhatWeb`.
4. **Web testing:** Burp Suite or ZAP first; then `ffuf`, Gobuster, and `sqlmap` in a safe lab.
5. **Traffic analysis:** Wireshark and `tcpdump`; practise with supplied PCAP files.
6. **CTF basics:** CyberChef, `hashid`, John the Ripper, `strings`, `file`, `xxd`, and `binwalk`.
7. **Forensics:** Autopsy, Sleuth Kit, Volatility, and ExifTool.
8. **Reverse engineering:** Ghidra, GDB, `checksec`, and pwntools.
9. **Windows/AD or wireless:** only after networking and authentication fundamentals are comfortable, and only with suitable lab equipment.

## Beginner practice environments

Use intentionally vulnerable or purpose-built environments instead of public systems:

- **OWASP Juice Shop:** https://owasp.org/www-project-juice-shop/
- **DVWA:** https://github.com/digininja/DVWA
- **Metasploitable 2:** https://docs.rapid7.com/metasploit/metasploitable-2/
- **OverTheWire Bandit:** https://overthewire.org/wargames/bandit/
- **picoCTF:** https://picoctf.org/
- **PortSwigger Web Security Academy:** https://portswigger.net/web-security

---

# 12. Find what is actually installed on your Kali machine

Kali's full package catalogue is not the same as the tools installed on your particular machine. To produce an inventory of installed packages whose names look security-related, run:

```bash
dpkg-query -W -f='${binary:Package}\n' | sort > installed-packages.txt
```

To see whether a particular command is available:

```bash
command -v nmap wireshark burpsuite ffuf gobuster sqlmap john hashcat ghidra
```

To see which package provides a command (when installed):

```bash
command -v nmap
 dpkg -S "$(command -v nmap)"
```

You can also browse Kali's live catalogue here:

- Kali Tools: https://www.kali.org/tools/
- All Kali Tools: https://www.kali.org/tools/all-tools/
- Kali metapackages and tool collections: https://www.kali.org/docs/general-use/metapackages/

If you share the output of `dpkg-query -W -f='${binary:Package}\n' | sort`, this guide can be narrowed to the exact tools installed on your machine rather than the general learning set.

---

# 13. Reference links

- Kali Linux tool catalogue: https://www.kali.org/tools/
- Kali Linux all-tools index: https://www.kali.org/tools/all-tools/
- Kali Linux metapackages: https://www.kali.org/docs/general-use/metapackages/
- Nmap documentation: https://nmap.org/book/man.html
- Wireshark documentation: https://www.wireshark.org/docs/
- Burp Suite documentation: https://portswigger.net/burp/documentation
- OWASP ZAP documentation: https://www.zaproxy.org/docs/
- Hashcat documentation: https://hashcat.net/wiki/
- John the Ripper: https://www.openwall.com/john/
- Metasploit documentation: https://docs.metasploit.com/
- Ghidra project: https://github.com/NationalSecurityAgency/ghidra
- Volatility 3 project: https://github.com/volatilityfoundation/volatility3
- Autopsy documentation: https://www.autopsy.com/support/

*Descriptions are intentionally high-level. Tool options, package names, and availability may vary by Kali release and installation profile; consult each tool's current documentation before use.*
