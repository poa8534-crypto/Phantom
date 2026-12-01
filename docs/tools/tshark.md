# tshark

**What it does:** Command-line Wireshark: reads, filters and summarises packet captures.

**Use it when:** you have a `.pcap` or `.pcapng` and need to list protocols, find requests, follow a conversation or pull out transferred data.

**Skip it when:** you only need file metadata (`capinfos`) or the capture is a single tiny packet you can read by eye.

**Commands:**
- `tshark -r FILE -q -z io,phs` (protocol hierarchy: what is in here)
- `tshark -r FILE -Y http.request -T fields -e ip.src -e http.host -e http.request.uri`
- `tshark -r FILE -q -z follow,tcp,ascii,0` (follow TCP stream 0)
- `tshark -r FILE --export-objects http,OUTDIR` (save files sent over HTTP)
- `tshark -r FILE -Y dns -T fields -e dns.qry.name`

**Reading the output:** Start with the protocol hierarchy, then look at the busiest or most unusual one. Cleartext protocols (HTTP, FTP, Telnet, SMTP) may hold credentials and flags directly. Odd DNS names can be exfiltrated data.

**Pitfalls:** Without `-q` or a filter it prints every packet. Use `-Y` for display filters and `-T fields -e` for clean columns. Run capture analysis on a copy; never run live capture without permission.

**Next:** A conversation of interest: `follow,tcp`. Exported files: `file`, then the matching tool. Encrypted TLS: look for keys or a keylog file.
