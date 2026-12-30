# profile.rb <verb>: what ship.sh reads out of App Store Connect's answers. No network.
#   pick <name>            stdin: /v1/profiles. The id of the ACTIVE profile named <name>, or "".
#   stale <name>           stdin: the same. The ids of the profiles named <name> that are not ACTIVE.
#   write <name> <file>    stdin: the same. Writes the ACTIVE profile to <file>, prints its uuid.
#   lacks <file> <entitlement|group:<id>>...   Each one the .mobileprovision does not grant.
#   id [<attr>=<value>]    stdin: any answer. The first id, or the first whose <attr> is <value>.
#   count                  stdin: any answer. How many it lists.
#   tester <group>         stdin: /v1/users. The body that makes the account holder a tester in
#                          the beta group <group>, or "" when the answer names no account holder.
require "json"; require "base64"
verb, *args = ARGV
profiles = lambda do |name|
  d = JSON.parse($stdin.read)["data"]
  (d.is_a?(Array) ? d : [d]).compact.select { |x| x["type"] == "profiles" && x.dig("attributes", "name") == name }
end
active = ->(x) { x.dig("attributes", "profileState") == "ACTIVE" }
case verb
when "pick"
  puts(profiles.(args[0]).find(&active)&.fetch("id").to_s)
when "stale"
  profiles.(args[0]).reject(&active).each { |x| puts x["id"] }
when "write"
  x = profiles.(args[0]).find(&active) or abort "profile: no ACTIVE profile named #{args[0]} in the answer"
  File.binwrite(args[1], Base64.decode64(x.dig("attributes", "profileContent").to_s))
  puts x.dig("attributes", "uuid")
when "lacks"
  # A .mobileprovision is a CMS envelope with the plist in the clear inside it.
  plist = File.binread(args[0]).force_encoding("BINARY")[/<\?xml.*<\/plist>/m] or abort "profile: #{args[0]} holds no plist"
  ent = plist[/<key>Entitlements<\/key>\s*<dict>(.*?)<\/dict>/m, 1].to_s
  args[1..].each do |want|
    if want.start_with?("group:")
      list = ent[/<key>com\.apple\.security\.application-groups<\/key>\s*<array>(.*?)<\/array>/m, 1].to_s
      puts want unless list.include?("<string>#{want.delete_prefix("group:")}</string>")
    else
      puts want unless ent =~ /<key>#{Regexp.escape(want)}<\/key>\s*<true\/>/
    end
  end
when "id"
  d = JSON.parse($stdin.read)["data"]
  d = [d].compact unless d.is_a?(Array)
  if args[0]
    k, v = args[0].split("=", 2)
    d = d.select { |x| x.dig("attributes", k) == v }
  end
  puts(d[0] ? d[0]["id"].to_s : "")
when "count"
  puts JSON.parse($stdin.read)["data"].to_a.size
when "tester"
  u = JSON.parse($stdin.read)["data"].to_a.find { |x| x.dig("attributes", "roles").to_a.include?("ACCOUNT_HOLDER") }
  if u
    a = u["attributes"]
    puts JSON.dump(data: { type: "betaTesters",
      attributes: { email: a["username"], firstName: a["firstName"], lastName: a["lastName"] },
      relationships: { betaGroups: { data: [{ type: "betaGroups", id: args[0] }] } } })
  end
else
  abort "profile: #{verb}: pick, stale, write, lacks, id, count or tester"
end
