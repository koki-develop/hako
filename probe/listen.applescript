-- PROBE, not for merge: writes each phrase VoiceOver says, with the time.
on stamp()
	return do shell script "perl -MTime::HiRes=time -e 'printf qq(%.2f), time'"
end stamp

set lastWords to ""
repeat
	set theWords to ""
	try
		with timeout of 5 seconds
			tell application "VoiceOver"
				set theWords to content of last phrase
			end tell
		end timeout
	on error errText number errNumber
		set theWords to "ERROR " & errNumber & " " & errText
	end try
	if theWords is not lastWords then
		set lastWords to theWords
		log stamp() & " VO: " & theWords
	end if
	delay 0.03
end repeat
