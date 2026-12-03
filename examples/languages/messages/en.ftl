# The seed shop's words in English. de.ftl and ar.ftl have the same
# messages in German and Arabic.

menu-language = Language
title = Seed shop

name = Your name
greeting = Hello, { $name }!
greeting-anyone = Hello!

packets = Packets
add-packet = Add a packet
# How many packets are in the basket.
basket = { $count ->
    [0] Your basket is empty.
    [one] { $count } packet of seeds
   *[other] { $count } packets of seeds
}
# The price of the basket, already written as a number.
total = Total: { $total }

delivery-date = Delivery date
# The delivery date, already written out.
delivery = We will deliver on { $date }.
