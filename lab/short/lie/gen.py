# Writes the attacks that are too long to type: gen.py <folder>. They stay out of git.
import os, sys
out = sys.argv[1]; os.makedirs(out, exist_ok=True)
def write(name, text): open(os.path.join(out, name), 'w', encoding='utf8', newline='').write(text)
names = lambda n: ', '.join(f'a{i}' for i in range(n))
jobs = f'''--@ job G01 199 locals in an edit part => 199: a chunk of Luau may have 200
--@ edit
local {names(199)} = 1
a198 = 199 return a198

--@ job G02 200 locals in a server part => 200
--@ server
local {names(200)} = 1
a199 = 200 return a199

--@ job G03 201 locals => BAD, or FAIL, with the line of the locals
--@ edit
local {names(201)} = 1
return 1
'''
write('g1.luau', jobs)
write('g2.luau', '--@ job G04 an edit part of 1,200,000 letters => 1200000\n--@ edit\nlocal s = "' + 'm' * 1_200_000 + '" return #s\n')
write('g3.luau', '--@ job G05 a server part of 186,000 letters and 300 values from edit => 300 186000\n--@ edit\nlocal t = {} for i = 1, 300 do t[i] = "v" .. i end return t\n--@ server\nlocal s = "' + 'm' * 186_000 + '" return #R[1], #s\n')
write('g4.luau', '--@ job G06 a text with Windows line ends => FAIL on line 6\n--@ server\nlocal a = 1\nlocal b = 2\n\nerror("boom")\n'.replace('\n', '\r\n'))
write('g5.luau', '--@ job G07 spelling differs from what is planted: 60 nested blocks => 60\n--@ server\nlocal n = 0\n' + 'do n += 1\n' * 60 + 'end ' * 60 + '\nreturn n\n')
