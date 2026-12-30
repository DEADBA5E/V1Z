# asc.rb <GET|POST|PATCH|DELETE> <path> [json body]: one App Store Connect API call with the key
# named in ~/.hive/var/asc.env (ASC_KEY_ID, ASC_ISSUER_ID, ASC_KEY_PATH; ASC_ENV names another file).
# Body to stdout, status and errors to stderr, exit 1 unless 2xx.
Encoding.default_external = Encoding::UTF_8
require "openssl"; require "json"; require "net/http"; require "base64"
env = File.readlines(File.expand_path(ENV["ASC_ENV"] || "~/.hive/var/asc.env"), encoding: "UTF-8")
  .grep(/^ASC_/).map { |l| l.strip.split("=", 2) }.to_h
key = OpenSSL::PKey::EC.new(File.read(env["ASC_KEY_PATH"]))
b64 = ->(s) { Base64.urlsafe_encode64(s, padding: false) }
h = b64.(JSON.dump(alg: "ES256", kid: env["ASC_KEY_ID"], typ: "JWT"))
now = Time.now.to_i
p = b64.(JSON.dump(iss: env["ASC_ISSUER_ID"], iat: now, exp: now + 600, aud: "appstoreconnect-v1"))
der = key.sign(OpenSSL::Digest::SHA256.new, "#{h}.#{p}")
r, s = OpenSSL::ASN1.decode(der).value.map { |v| v.value.to_s(2).rjust(32, "\0")[-32, 32] }
jwt = "#{h}.#{p}.#{b64.(r + s)}"
m, path, body = ARGV
uri = URI("https://api.appstoreconnect.apple.com#{path}")
verb = { "GET" => Net::HTTP::Get, "POST" => Net::HTTP::Post, "PATCH" => Net::HTTP::Patch, "DELETE" => Net::HTTP::Delete }[m] or abort "asc: #{m}: GET, POST, PATCH or DELETE"
req = verb.new(uri)
req["Authorization"] = "Bearer #{jwt}"; req["Content-Type"] = "application/json"; req.body = body if body
res = Net::HTTP.start(uri.host, uri.port, use_ssl: true) { |x| x.request(req) }
$stderr.puts "#{res.code} #{path}"
(JSON.parse(res.body.to_s)["errors"] rescue []).to_a.each { |e| $stderr.puts "  #{e["status"]} #{e["title"]}: #{e["detail"]}" }
puts res.body.to_s
exit(res.code.start_with?("2") ? 0 : 1)
