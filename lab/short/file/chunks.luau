-- What two place files hold, without Studio and without Lune's reader: every property of every class with its type and size, from the raw chunks.
-- usage: lune run chunks.luau -- <a.rbxl> <b.rbxl>      prints what only one of them has
local fs, serde, a = require("@lune/fs"), require("@lune/serde"), require("@lune/process").args
local function unlz4(b, size)      -- one raw LZ4 block
	local o, i, n, last = buffer.create(size), 0, 0, buffer.len(b)
	local function more(x) if x == 15 then repeat local y = buffer.readu8(b, i) i += 1 x += y until y < 255 end return x end
	while true do
		local token = buffer.readu8(b, i) i += 1
		local lit = more(token // 16) buffer.copy(o, n, b, i, lit) i += lit n += lit
		if i >= last then return buffer.tostring(o) end
		local back = buffer.readu16(b, i) i += 2
		local len = more(token % 16) + 4
		if back >= len then buffer.copy(o, n, o, n - back, len) n += len else for _ = 1, len do buffer.writeu8(o, n, buffer.readu8(o, n - back)) n += 1 end end
	end
end
local function look(path)
	local b, at, class, count, out, total = buffer.fromstring(fs.readFile(path)), 32, {}, {}, {}, 0
	while true do
		local name, packed, plain = buffer.readstring(b, at, 4), buffer.readu32(b, at + 4), buffer.readu32(b, at + 8) at += 16
		if name == "END\0" then break end
		local d if packed == 0 then d = buffer.readstring(b, at, plain) at += plain else
			local s = buffer.readstring(b, at, packed) at += packed
			d = if s:sub(1, 4) == "\40\181\47\253" then serde.decompress("zstd", s) else unlz4(buffer.fromstring(s), plain) end
		total += #d
		local c = buffer.fromstring(d)
		if name == "INST" then local id, n = buffer.readu32(c, 0), buffer.readu32(c, 4) class[id] = buffer.readstring(c, 8, n) count[id] = buffer.readu32(c, 9 + n) out["INST " .. class[id]] = tostring(count[id])
		elseif name == "PROP" then local id, n = buffer.readu32(c, 0), buffer.readu32(c, 4) out[`PROP {class[id]}.{buffer.readstring(c, 8, n)}`] = `type {buffer.readu8(c, 8 + n)}, {#d} bytes`
		else out[name] = #d .. " bytes" end
	end
	return out, total
end
local x, nx = look(a[#a - 1]) local y, ny = look(a[#a]) local n = 0
for k in x do n += 1 end print(n .. " kinds of chunk, " .. nx .. " and " .. ny .. " bytes unpacked")
local o = {} for k, v in x do if y[k] ~= v then table.insert(o, `{k}: {v} -> {y[k] or "LOST"}`) end end for k, v in y do if not x[k] then table.insert(o, `{k}: NEW, {v}`) end end
table.sort(o) print(#o .. " differ") for _, l in o do print("  " .. l) end
