# whois

**What it does:** Shows registration data for a domain or IP address.

**Use it when:** an OSINT challenge asks who owns a domain, or you want contact and name server details for a target.

**Skip it when:** you only need the IP of a name (`dig`) or the page content (`curl`).

**Commands:**
- `whois DOMAIN`
- `whois IPADDRESS`

**Reading the output:** Look for registrant name and email, creation and expiry dates, name servers and the registrar. Many domains hide the owner behind a privacy service.

**Pitfalls:** Output formats differ between registries. Data is often redacted. Only query public information relevant to the task.

**Next:** Name servers or IPs: `dig`. Email or username leads: the OSINT tools. Subdomains: `theHarvester` or certificate transparency.
