-- PROBE, not for merge: writes each phrase VoiceOver says, with the time.
set before to ""
repeat
	try
		tell application "VoiceOver" to set said to content of last phrase
		if said is not before then
			set before to said
			log (do shell script "perl -MTime::HiRes=time -e 'printf \"%.2f\", time'") & " VO: " & said
		end if
	on error message number n
		if message is not before then
			set before to message
			log (do shell script "perl -MTime::HiRes=time -e 'printf \"%.2f\", time'") & " error " & n & ": " & message
		end if
	end try
	delay 0.05
end repeat
